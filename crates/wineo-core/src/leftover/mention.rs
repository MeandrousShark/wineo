//! Finding a prefix's folder in text a person wrote: a value, an argument, or
//! a whole shell command.

use std::path::{Path, PathBuf};

use crate::paths::{self, Paths};

/// Where the prefixes are and what a path to them can start with.
pub(super) struct Mentions {
    home: Option<String>,
    /// The prefix folder as wineo names it and as it resolves, for `Z:`
    /// paths, which ignore case.
    roots: Vec<String>,
    /// The prefix folder's own name.
    folder: String,
    portable: Option<PathBuf>,
}

/// One text, ready to be searched for many prefixes.
pub(super) struct Mention<'a> {
    mentions: &'a Mentions,
    /// The whole text as one path, for a name with spaces in it.
    whole: Option<PathBuf>,
    /// The text with every path in it spelled one way: as it is, and with a
    /// shell's quotes and backslashes taken out.
    forms: Vec<String>,
}

impl Mentions {
    pub(super) fn new(paths: &Paths) -> Self {
        let root = paths.default_prefix_root();
        let roots = [root.clone(), paths::resolve(&root)]
            .iter()
            .filter_map(|root| root.to_str().map(str::to_lowercase))
            .collect();
        Self {
            home: paths.home().to_str().map(str::to_owned),
            roots,
            folder: root
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            portable: paths.portable_root().map(Path::to_owned),
        }
    }

    pub(super) fn read(&self, text: &str) -> Mention<'_> {
        let plain = self.spell(text);
        let shell = self.spell(&unquoted(text));
        let whole = self.expand_home(text);
        let whole = Path::new(&whole);
        let whole = match &self.portable {
            Some(root) if !whole.is_absolute() => Some(root.join(whole)),
            _ => whole.is_absolute().then(|| whole.to_owned()),
        };
        Mention {
            mentions: self,
            whole,
            forms: if shell == plain {
                vec![plain]
            } else {
                vec![plain, shell]
            },
        }
    }

    /// Slashes one way and single, and the home folder written out.
    fn spell(&self, text: &str) -> String {
        let mut spelled = String::with_capacity(text.len());
        for char in text.chars() {
            let char = if char == '\\' { '/' } else { char };
            if char == '/' && spelled.ends_with('/') {
                continue;
            }
            spelled.push(char);
            if spelled.ends_with("/./") {
                spelled.truncate(spelled.len() - 2);
            }
        }
        self.expand_home(&spelled)
    }

    fn expand_home(&self, text: &str) -> String {
        let Some(home) = &self.home else {
            return text.to_owned();
        };
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(char) = rest.chars().next() {
            let starts = out.chars().next_back().is_none_or(separates);
            let taken = if rest.starts_with("${HOME}") {
                Some("${HOME}".len())
            } else if rest.starts_with("$HOME") && !rest[5..].starts_with(is_word) {
                Some("$HOME".len())
            } else if starts && (rest == "~" || rest.starts_with("~/")) {
                Some(1)
            } else {
                None
            };
            match taken {
                Some(length) => {
                    out.push_str(home);
                    rest = &rest[length..];
                }
                None => {
                    out.push(char);
                    rest = &rest[char.len_utf8()..];
                }
            }
        }
        out
    }
}

impl Mention<'_> {
    /// Every place the text has a whole path to, resolved.
    pub(super) fn places(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = self.whole.iter().map(|path| paths::resolve(path)).collect();
        for form in &self.forms {
            found.extend(
                form.split(separates)
                    .filter(|part| part.len() > 1 && part.starts_with('/'))
                    .map(|part| paths::resolve(Path::new(part))),
            );
        }
        found
    }

    /// Whether the text has the prefix `name`, at `real`, by its folder's
    /// name after the prefix folder's. Only a whole path that leads somewhere
    /// else isn't it: one that starts with anything unknown could be.
    pub(super) fn names(&self, name: &str, real: &Path) -> bool {
        let tail = format!("{}/{name}", self.mentions.folder);
        let folded = tail.to_lowercase();
        self.forms.iter().any(|form| {
            occurrences(form, &tail).any(|start| {
                !start.starts_with('/')
                    || start.contains(['$', '*', '?'])
                    || paths::resolve(Path::new(&format!("{start}{tail}"))) == real
            }) || {
                // A Windows path, whose case doesn't matter. Only `Z:` is
                // known to be the whole disk.
                let form = form.to_lowercase();
                form.match_indices(":/").any(|(colon, _)| {
                    let Some(drive) = form[..colon]
                        .chars()
                        .next_back()
                        .filter(char::is_ascii_alphabetic)
                    else {
                        return false;
                    };
                    let path = &form[colon + 1..];
                    occurrences(path, &folded).any(|start| {
                        drive != 'z'
                            || self.mentions.roots.iter().any(|root| {
                                *root == format!("{start}{}", self.mentions.folder.to_lowercase())
                            })
                    })
                })
            }
        })
    }
}

/// The start of the path before each whole `tail` in `text`: back to what
/// can't be in a path, and empty for one that begins with `tail`.
fn occurrences<'a>(text: &'a str, tail: &'a str) -> impl Iterator<Item = &'a str> {
    text.match_indices(tail).filter_map(move |(at, _)| {
        let before = &text[..at];
        if before.ends_with(is_name) {
            return None;
        }
        let mut after = text[at + tail.len()..].chars();
        let ends = match after.next() {
            None => true,
            // A period ending a sentence isn't part of the name.
            Some('.') => !after.next().is_some_and(is_name),
            Some(char) => !is_name(char),
        };
        ends.then(|| {
            let from = before
                .char_indices()
                .rfind(|(_, char)| separates(*char))
                .map_or(0, |(index, char)| index + char.len_utf8());
            &before[from..]
        })
    })
}

fn is_word(char: char) -> bool {
    char.is_alphanumeric() || char == '_'
}

/// What a name goes on with. A space or another sign might, but taking it for
/// the end only finds more.
fn is_name(char: char) -> bool {
    is_word(char) || matches!(char, '-' | '.')
}

/// What stands between a path and the rest of a command.
fn separates(char: char) -> bool {
    char.is_whitespace()
        || matches!(
            char,
            '"' | '\'' | '`' | '=' | ':' | ';' | ',' | '(' | ')' | '<' | '>' | '|' | '&'
        )
}

fn unquoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(char) = chars.next() {
        match char {
            '"' | '\'' => {}
            '\\' if chars
                .peek()
                .is_some_and(|next| !next.is_alphanumeric() && *next != '\\') => {}
            _ => out.push(char),
        }
    }
    out
}
