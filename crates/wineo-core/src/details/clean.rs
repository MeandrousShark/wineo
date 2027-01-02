//! Text from a source, made fit to keep or to show.
//!
//! An answer may be 1 MiB of anything, and is read while no other request can
//! go out, so each of these takes time in proportion to its input.

use crate::library;

const SUMMARY_MAX_CHARS: usize = 4000;
// A broken answer or file could hold anything. Real names are well within
// these.
pub(super) const NAME_MAX_CHARS: usize = 200;
pub(super) const MAX_NAMES: usize = 20;
/// From the `&` to the `;`. None that `character` knows is near it.
const ENTITY_MAX_BYTES: usize = 32;

/// Elements that start and end on a line of their own.
const BLOCKS: [&str; 28] = [
    "address",
    "article",
    "blockquote",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "td",
    "th",
    "title",
    "tr",
    "ul",
];

/// A source's text as it's kept: without HTML, cleaned as notes are, without
/// characters that change which way text runs, and cut. None when nothing is
/// left.
pub(super) fn summary(text: &str) -> Option<String> {
    plain(&without_html(text))
}

/// `summary` for text whose HTML is out already. Taking it out twice would
/// lose a `<b>` that was meant as text.
pub(super) fn plain(text: &str) -> Option<String> {
    let text = library::clean_notes(&text.replace(turns_text, ""))?;
    Some(cut(text.trim(), SUMMARY_MAX_CHARS))
}

pub(super) fn cut(text: &str, most: usize) -> String {
    let cut: String = text.chars().take(most).collect();
    cut.trim_end().to_owned()
}

/// A name from a source or a file of its answers, as `line` has it, and cut.
pub(super) fn name(name: &str) -> Option<String> {
    Some(cut(&line(name)?, NAME_MAX_CHARS))
}

/// The first of `names` with something in them to show. Each stays as it
/// came, but for one that's too long.
pub(super) fn names(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let kept = names.into_iter().filter_map(kept_name);
    kept.take(MAX_NAMES).collect()
}

pub(super) fn kept_name(raw: String) -> Option<String> {
    let clean = name(&raw)?;
    let is_long = raw.chars().nth(NAME_MAX_CHARS).is_some();
    Some(if is_long { clean } else { raw })
}

/// A name on one line, with nothing in it that a terminal or the text around
/// it would act on. None when nothing is left.
pub fn line(name: &str) -> Option<String> {
    let spaced: String = name
        .chars()
        .filter(|c| !turns_text(*c))
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect();
    let name = spaced.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

fn turns_text(c: char) -> bool {
    matches!(
        c,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// The words of `html`, with its entities decoded once the tags are out, so
/// `&lt;b&gt;` is `<b>`. Text without a tag keeps its lines as they are.
fn without_html(html: &str) -> String {
    let (text, had_tags) = without_tags(html);
    let text = decoded(&text);
    if had_tags { tidied(&text) } else { text }
}

/// `html` without its tags, and whether it had any.
fn without_tags(html: &str) -> (String, bool) {
    let mut text = String::with_capacity(html.len());
    let mut had_tags = false;
    // What was looked for up to the end and not found isn't looked for again.
    let mut no_comment_end = false;
    let mut unended: Vec<&str> = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        if !no_comment_end && let Some(comment) = rest.strip_prefix("<!--") {
            // `<!-->` and `<!--->` are whole comments.
            let after = comment
                .strip_prefix('>')
                .or_else(|| comment.strip_prefix("->"))
                .or_else(|| Some(&comment[comment.find("-->")? + 3..]));
            if let Some(after) = after {
                rest = after;
                had_tags = true;
                continue;
            }
            no_comment_end = true;
        }
        let Some((tag, after)) = Tag::at(rest) else {
            text.push('<');
            rest = &rest[1..];
            continue;
        };
        had_tags = true;
        rest = after;
        let is_break = tag.is("br");
        if is_break || BLOCKS.iter().any(|block| tag.is(block)) {
            text.truncate(text.trim_end_matches([' ', '\t']).len());
            if is_break || !text.ends_with('\n') {
                text.push('\n');
            }
            // The source often has a line break there too.
            rest = rest
                .strip_prefix("\r\n")
                .or_else(|| rest.strip_prefix('\n'))
                .unwrap_or(rest);
        } else if !tag.closes
            && let Some(name) = ["script", "style"].into_iter().find(|name| tag.is(name))
            && !unended.contains(&name)
        {
            // One that never ends loses only its tag.
            match closing(rest, name) {
                Some(end) => rest = &rest[end..],
                None => unended.push(name),
            }
        }
    }
    text.push_str(rest);
    (text, had_tags)
}

struct Tag<'a> {
    /// Empty for `<!DOCTYPE>` and `<?xml?>`.
    name: &'a str,
    closes: bool,
}

impl<'a> Tag<'a> {
    /// The tag `text` starts with and what follows it. None when its `<`
    /// starts none, or when the next `<` comes before its end: one that was
    /// never closed takes no words with it.
    fn at(text: &'a str) -> Option<(Self, &'a str)> {
        let inside = text.strip_prefix('<')?;
        let (closes, named) = match inside.strip_prefix('/') {
            Some(named) => (true, named),
            None => (false, inside),
        };
        let is_named = named.starts_with(|c: char| c.is_ascii_alphabetic());
        let declares = inside
            .strip_prefix(['!', '?'])
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()));
        if !is_named && !declares {
            return None;
        }
        let limit = inside.find('<').unwrap_or(inside.len());
        let end = tag_end(&inside[..limit])?;
        let length = named
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>'))
            .unwrap_or(named.len());
        let tag = Self {
            name: &named[..length],
            closes,
        };
        Some((tag, &inside[end + 1..]))
    }

    fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }
}

/// Where the tag's `>` is: the first outside quotes, or just the first when
/// a quote is left open.
fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (at, byte) in tag.bytes().enumerate() {
        match (byte, quote) {
            (b'>', None) => return Some(at),
            (b'"' | b'\'', None) => quote = Some(byte),
            (_, Some(open)) if byte == open => quote = None,
            _ => {}
        }
    }
    tag.find('>')
}

/// Where the closing tag of the element `name` starts.
fn closing(text: &str, name: &str) -> Option<usize> {
    text.match_indices("</")
        .map(|(at, _)| at)
        .find(|at| Tag::at(&text[*at..]).is_some_and(|(tag, _)| tag.is(name)))
}

/// Lines without spaces around them, and never two empty ones in a row. The
/// source of a page has both where a browser shows nothing.
fn tidied(text: &str) -> String {
    let mut tidied = String::with_capacity(text.len());
    let mut was_empty = false;
    for line in text.lines().map(str::trim) {
        if !line.is_empty() || !was_empty {
            tidied.push_str(line);
            tidied.push('\n');
        }
        was_empty = line.is_empty();
    }
    tidied
}

/// `text` with its HTML entities as the characters they stand for, each once,
/// so `&amp;lt;` is `&lt;`. One that isn't known stays as it is.
fn decoded(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        decoded.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest
            .bytes()
            .take(ENTITY_MAX_BYTES)
            .position(|byte| byte == b';');
        match end.and_then(|end| Some((character(&rest[1..end])?, end))) {
            Some((character, end)) => {
                decoded.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded.push_str(rest);
    decoded
}

fn character(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let (digits, radix) = match number.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16),
            None => (number, 10),
        };
        // The parser takes a plus sign too.
        if digits.starts_with('+') {
            return None;
        }
        return char::from_u32(u32::from_str_radix(digits, radix).ok()?);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "copy" => '\u{a9}',
        "reg" => '\u{ae}',
        "trade" => '\u{2122}',
        "hellip" => '\u{2026}',
        "bull" => '\u{2022}',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
