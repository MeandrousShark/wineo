//! Finding a prefix's folder in text a person wrote: a value, an argument, or
//! a whole shell command.
//!
//! Nothing here runs or expands a command. A prefix counts as named by a path
//! to it, by its name after anything unknown (`$BASE/old-game`), or by its
//! name anywhere in text that also names the prefix folder. A hook that puts
//! the name itself together, or that calls a script, isn't seen.

use std::path::{Path, PathBuf};

use crate::paths::{self, Paths};
use crate::winpath;

/// Where the prefixes are and what a path to them can start with.
pub(super) struct Mentions {
    home: Option<String>,
    /// The prefix folder as wineo names it and as it resolves, in lowercase,
    /// for `Z:` paths, which ignore case.
    roots: Vec<String>,
    /// The prefix folder's own name.
    folder: String,
    portable: Option<PathBuf>,
}

/// One text, ready to be searched for many prefixes.
pub(super) struct Mention<'a> {
    mentions: &'a Mentions,
    text: String,
    /// The whole text as one path, for a name with spaces in it.
    whole: Option<PathBuf>,
    /// The text with every path in it spelled one way: as it is, and as a
    /// shell reads it.
    forms: Vec<String>,
    /// `forms` in lowercase, without the paths that lead up to the prefix
    /// folder, so those aren't taken for a prefix's name.
    words: Vec<String>,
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
        let mut forms = vec![
            self.spell(text),
            self.spell(&unquoted(text)),
            // Not every apostrophe is a quote.
            self.spell(&without_quotes(text)),
        ];
        forms.dedup();
        let whole = self.expand_home(text);
        let whole = Path::new(&whole);
        let whole = match &self.portable {
            Some(root) if !whole.is_absolute() => Some(root.join(whole)),
            _ => whole.is_absolute().then(|| whole.to_owned()),
        };
        Mention {
            mentions: self,
            text: text.to_owned(),
            whole,
            words: forms.iter().map(|form| self.without_folder(form)).collect(),
            forms,
        }
    }

    fn without_folder(&self, form: &str) -> String {
        let folder = self.folder.to_lowercase();
        let mut form = form.to_lowercase();
        let paths: Vec<(usize, usize)> = occurrences(&form, &folder)
            .map(|(at, start)| (at - start.len(), at + folder.len()))
            .collect();
        for (from, to) in paths.into_iter().rev() {
            form.replace_range(from..to, " ");
        }
        form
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
    /// Every whole path in the text.
    pub(super) fn paths(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = self.whole.iter().cloned().collect();
        for form in &self.forms {
            found.extend(
                form.split(separates)
                    .filter(|part| part.len() > 1 && part.starts_with('/'))
                    .map(PathBuf::from),
            );
        }
        found
    }

    /// Every Windows path in the text, up to the next space, the next quote,
    /// and the end, since any of them can end one.
    pub(super) fn windows_paths(&self) -> Vec<&str> {
        let mut found = Vec::new();
        for (colon, _) in self.text.match_indices(':') {
            let Some(at) = colon.checked_sub(1).filter(|at| {
                self.text.is_char_boundary(*at) && !self.text[..*at].ends_with(is_word)
            }) else {
                continue;
            };
            let path = &self.text[at..];
            if !winpath::is_windows_path(path) {
                continue;
            }
            let until = |ends: fn(char) -> bool| {
                let end = path[2..].find(ends).map_or(path.len(), |end| end + 2);
                &path[..end]
            };
            found.extend([
                until(separates),
                until(|char| matches!(char, '"' | '\'')),
                path,
            ]);
        }
        found
    }

    /// Whether the text names the prefix `name`, by its folder's name after
    /// the prefix folder's, or right after something unknown. Of whole paths,
    /// only the ones `is_it` says yes to.
    pub(super) fn names(&self, name: &str, is_it: impl Fn(&Path) -> bool) -> bool {
        let tail = format!("{}/{name}", self.mentions.folder);
        let folded = tail.to_lowercase();
        let name_folded = name.to_lowercase();
        self.forms.iter().any(|form| {
            occurrences(form, &tail)
                .any(|(_, start)| is_unknown(start) || is_it(Path::new(&format!("{start}{tail}"))))
                || occurrences(form, name)
                    .any(|(_, start)| start.ends_with('/') && start.contains(UNKNOWN))
                || {
                    // A Windows path, whose case doesn't matter. Only `Z:` is
                    // known to be the whole disk.
                    let form = form.to_lowercase();
                    form.match_indices(":/").any(|(colon, _)| {
                        let path = &form[colon + 1..];
                        if form[..colon].ends_with('z') {
                            self.mentions.roots.iter().any(|root| {
                                path.strip_prefix(root.as_str())
                                    .and_then(|path| path.strip_prefix('/'))
                                    .and_then(|path| path.strip_prefix(name_folded.as_str()))
                                    .is_some_and(ends_name)
                            })
                        } else {
                            form[..colon].ends_with(|char: char| char.is_ascii_alphabetic())
                                && occurrences(path, &folded).next().is_some()
                        }
                    })
                }
        })
    }

    /// Whether the text names the prefix folder in a way that isn't one of
    /// `paths`.
    pub(super) fn names_folder(&self) -> bool {
        self.forms.iter().any(|form| {
            occurrences(form, &self.mentions.folder).any(|(_, start)| is_unknown(start))
        })
    }

    /// Whether the text has `name` anywhere, as a whole word, besides on the
    /// way to the prefix folder.
    pub(super) fn has_word(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.words
            .iter()
            .any(|form| occurrences(form, &name).next().is_some())
    }
}

/// What a shell or Windows puts something else in place of.
const UNKNOWN: [char; 9] = ['$', '*', '?', '{', '}', '%', '[', ')', '`'];

/// Whether a path that starts like this could lead anywhere.
fn is_unknown(start: &str) -> bool {
    !start.starts_with('/') || start.contains(UNKNOWN)
}

/// Where each whole `tail` in `text` is, with the start of its path: back to
/// what can't be in one, and empty for one that begins with `tail`.
fn occurrences<'a>(text: &'a str, tail: &'a str) -> impl Iterator<Item = (usize, &'a str)> {
    text.match_indices(tail).filter_map(move |(at, _)| {
        let before = &text[..at];
        if before.ends_with(is_name) || !ends_name(&text[at + tail.len()..]) {
            return None;
        }
        let from = before
            .char_indices()
            // These end what a shell puts its own text in place of.
            .rfind(|(_, char)| separates(*char) && !matches!(char, ')' | '`'))
            .map_or(0, |(index, char)| index + char.len_utf8());
        Some((at, &before[from..]))
    })
}

/// Whether a name can end before `after`.
fn ends_name(after: &str) -> bool {
    let mut after = after.chars();
    match after.next() {
        None => true,
        // A period ending a sentence isn't part of the name.
        Some('.') => !after.next().is_some_and(is_name),
        Some(char) => !is_name(char),
    }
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

/// `text` as a shell reads it, but a backslash before a letter or number is
/// taken for a Windows path's.
fn unquoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut quote = None;
    while let Some(char) = chars.next() {
        match (char, quote) {
            ('"' | '\'', None) => quote = Some(char),
            (_, Some(end)) if char == end => quote = None,
            ('\\', None | Some('"')) => match chars.peek() {
                Some(next) if !next.is_alphanumeric() => {
                    out.push(*next);
                    chars.next();
                }
                _ => out.push(char),
            },
            _ => out.push(char),
        }
    }
    out
}

fn without_quotes(text: &str) -> String {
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
