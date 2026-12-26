//! Whether text a person wrote names a prefix.
//!
//! A value that is one whole path is compared by where it leads. In anything
//! else, so is what follows an `=` and each part of a list of paths, and the
//! prefix's folder name counts wherever it stands as a whole word, whatever the
//! text means by it. That finds more than is there, and what it
//! finds is only left off the list.
//!
//! What isn't seen: a hook that puts the name together from pieces or calls a
//! script, a command that gets to the prefix through a link or a mount with
//! another name, a bind mount of a folder inside the prefix, and a link in a
//! used prefix deeper than its drives and user folders, such as
//! `drive_c/Program Files/X`.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::paths::Paths;
use crate::winpath;

/// The names to look for, all at once.
#[derive(Default)]
pub(super) struct Names {
    /// By the first word in each, so one pass over a text finds any of them.
    by_word: HashMap<String, Vec<Name>>,
    /// The few that have no word in them.
    wordless: Vec<(usize, String)>,
}

struct Name {
    index: usize,
    /// What it has before its first word.
    before: String,
    rest: String,
}

impl Names {
    pub(super) fn new<'a>(names: impl Iterator<Item = &'a str>) -> Self {
        let mut found = Self::default();
        for (index, name) in names.enumerate() {
            let name = name.to_lowercase();
            for name in [unescaped(&name), name] {
                match words(&name).next() {
                    Some((at, word)) => {
                        found
                            .by_word
                            .entry(word.to_owned())
                            .or_default()
                            .push(Name {
                                index,
                                before: name[..at].to_owned(),
                                rest: name[at..].to_owned(),
                            });
                    }
                    None => found.wordless.push((index, name.clone())),
                }
            }
        }
        found
    }

    /// The names in `text`, by their place in what `new` was given.
    pub(super) fn find(&self, text: &str) -> Vec<usize> {
        let broken = broken_at_escapes(text).to_lowercase();
        let text = text.to_lowercase();
        let mut forms = vec![unescaped(&text), broken, text];
        if forms.iter().any(|form| form.contains('%')) {
            let decoded: Vec<String> = forms.iter().map(|form| percent_decoded(form)).collect();
            forms.extend(decoded);
        }
        let mut found = Vec::new();
        for form in &forms {
            for (at, word) in words(form) {
                // A period can end a sentence as well as a name.
                let short = word.trim_end_matches('.');
                for key in [Some(word), (short != word).then_some(short)] {
                    let names = key.and_then(|key| self.by_word.get(key));
                    found.extend(
                        names
                            .into_iter()
                            .flatten()
                            .filter(|name| name.is_at(form, at))
                            .map(|name| name.index),
                    );
                }
            }
            let wordless = self.wordless.iter();
            found.extend(
                wordless
                    .filter(|(_, name)| form.contains(name))
                    .map(|(index, _)| index),
            );
        }
        found
    }
}

impl Name {
    /// Whether it's in `text` with its first word at `at`.
    fn is_at(&self, text: &str, at: usize) -> bool {
        text[..at].ends_with(&self.before)
            && text[at..].strip_prefix(&self.rest).is_some_and(|after| {
                !after
                    .trim_start_matches('.')
                    .starts_with(|char| is_word(char) && char != '.')
                    || self.rest.ends_with(|char| !is_word(char))
            })
    }
}

/// Every longest run of what a plain name is made of, and where it starts.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut rest = 0;
    std::iter::from_fn(move || {
        let start = rest + text[rest..].find(is_word)?;
        let end = text[start..]
            .find(|char| !is_word(char))
            .map_or(text.len(), |length| start + length);
        rest = end;
        Some((start, &text[start..end]))
    })
}

fn is_word(char: char) -> bool {
    char.is_alphanumeric() || matches!(char, '_' | '-' | '.')
}

/// `text` without a shell's quotes and backslashes. Escaped quotes go too, so
/// a name with one in it is found however the shell was told.
fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(char) = chars.next() {
        let char = if char == '\\' {
            chars.next()
        } else {
            Some(char)
        };
        out.extend(char.filter(|char| !matches!(char, '"' | '\'')));
    }
    out
}

/// `text` with a space for every escape, such as `\n` or `\x0a`, whose letters
/// would otherwise run into a name right after it. Backslashes in a row are one
/// escape written inside another text.
fn broken_at_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(char) = chars.next() {
        if matches!(char, '"' | '\'') {
            continue;
        }
        if char != '\\' {
            out.push(char);
            continue;
        }
        while chars.next_if_eq(&'\\').is_some() {}
        let (digits, base) = match chars.next() {
            // Dropped like any other quote.
            Some('"' | '\'') => continue,
            Some('x') => (2, 16),
            Some('u') => (4, 16),
            Some('U') => (8, 16),
            Some('0'..='7') => (2, 8),
            _ => (0, 10),
        };
        for _ in 0..digits {
            chars.next_if(|char| char.is_digit(base));
        }
        out.push(' ');
    }
    out
}

fn percent_decoded(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let hex = after.get(..2).and_then(|hex| {
            let hex = std::str::from_utf8(hex).ok()?;
            u8::from_str_radix(hex, 16).ok()
        });
        match hex.filter(|_| byte == b'%') {
            Some(decoded) => {
                bytes.push(decoded);
                rest = &after[2..];
            }
            None => {
                bytes.push(byte);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&bytes).to_lowercase()
}

/// What in `text` can be a path by itself: what follows its first `=`, as in
/// `--prefix=/x`, and each part of a list such as `PATH` or `WINEPATH`.
pub(super) fn pieces(text: &str) -> Vec<String> {
    let value = text.split_once('=').map(|(_, value)| value);
    let mut found: Vec<String> = value.into_iter().map(str::to_owned).collect();
    for list in [Some(text), value].into_iter().flatten() {
        let mut before = "";
        for part in list.split([':', ';']) {
            // The colon after a drive's letter is no separator, or could be.
            if before.len() == 1 && before.is_ascii() {
                found.push(format!("{before}:{part}"));
            }
            found.push(part.to_owned());
            before = part;
        }
    }
    found
}

/// Where `text` leads if all of it is one path. `key` is what it's the value
/// of, since only some are relative to a portable folder, and `prefix` is
/// what its Windows paths are in.
pub(super) fn whole_path(
    paths: &Paths,
    key: &str,
    text: &str,
    prefix: Option<&std::path::Path>,
) -> Option<PathBuf> {
    if winpath::is_windows_path(text) {
        return prefix
            .and_then(|prefix| winpath::to_unix_lenient(prefix, text))
            .or_else(|| winpath::on_whole_disk(text));
    }
    for home in ["$HOME", "${HOME}"] {
        if let Some(rest) = text.strip_prefix(home)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return Some(paths.home().join(rest.trim_start_matches('/')));
        }
    }
    let path = paths.expand(text);
    if path.is_absolute() {
        return Some(path);
    }
    let relative = matches!(key, "prefix" | "exe" | "cwd" | "rom") || key.ends_with("_root");
    paths
        .portable_root()
        .filter(|_| relative)
        .map(|root| root.join(path))
}
