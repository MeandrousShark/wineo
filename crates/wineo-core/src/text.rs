//! What core says, as values another language can word.
//!
//! `Text` is one sentence: a message id and its arguments. `Message` is an
//! error or a warning kept whole: the finished English, and the layers it was
//! made from. Both print English, so `--json`, logs, and an unconverted
//! caller read what they always did, and a front end words a `Message` in the
//! language it speaks with `Message::worded`.
//!
//! Core's English is in `locales/en-US/`, worded by a bundle of core's own, and
//! a language that words core sits beside it.
//! Nothing here reads the active language or registers a catalog.

use std::borrow::Cow;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize, Serializer};
use wineo_l10n::{Catalog, FluentArgs, Language, Messages, catalog, shared};

mod layers;
mod message;
mod report;

pub use message::{Message, Say, Worded};

use message::Parts;

/// Core's catalogs, for a front end to register beside its own.
pub const CATALOGS: &[Catalog] = &[
    catalog!("en-US", "app.ftl"),
    catalog!("en-US", "art.ftl"),
    catalog!("en-US", "build.ftl"),
    catalog!("en-US", "clone.ftl"),
    catalog!("en-US", "config.ftl"),
    catalog!("en-US", "details.ftl"),
    catalog!("en-US", "download.ftl"),
    catalog!("en-US", "epic.ftl"),
    catalog!("en-US", "error.ftl"),
    catalog!("en-US", "files.ftl"),
    catalog!("en-US", "gog.ftl"),
    catalog!("en-US", "gog-folder.ftl"),
    catalog!("en-US", "gog-galaxy.ftl"),
    catalog!("en-US", "gog-package.ftl"),
    catalog!("en-US", "gog-update.ftl"),
    catalog!("en-US", "heroic.ftl"),
    catalog!("en-US", "heroic-args.ftl"),
    catalog!("en-US", "import.ftl"),
    catalog!("en-US", "keys.ftl"),
    catalog!("en-US", "launch.ftl"),
    catalog!("en-US", "leftover.ftl"),
    catalog!("en-US", "library.ftl"),
    catalog!("en-US", "list.ftl"),
    catalog!("en-US", "operation.ftl"),
    catalog!("en-US", "portable.ftl"),
    catalog!("en-US", "prefix.ftl"),
    catalog!("en-US", "process.ftl"),
    catalog!("en-US", "roms.ftl"),
    catalog!("en-US", "runners.ftl"),
    catalog!("en-US", "snapshot.ftl"),
    catalog!("en-US", "steam.ftl"),
    catalog!("en-US", "supervisor.ftl"),
    catalog!("en-US", "target.ftl"),
    catalog!("en-US", "trash.ftl"),
    catalog!("en-US", "validate.ftl"),
    catalog!("en-GB", "epic.ftl"),
    catalog!("en-GB", "error.ftl"),
    catalog!("en-GB", "gog.ftl"),
    catalog!("en-GB", "gog-update.ftl"),
    catalog!("en-GB", "import.ftl"),
    catalog!("en-GB", "keys.ftl"),
    catalog!("en-GB", "library.ftl"),
    catalog!("en-GB", "portable.ftl"),
    catalog!("en-GB", "prefix.ftl"),
    catalog!("en-GB", "validate.ftl"),
    catalog!("en-x-engwish", "app.ftl"),
    catalog!("en-x-engwish", "art.ftl"),
    catalog!("en-x-engwish", "build.ftl"),
    catalog!("en-x-engwish", "clone.ftl"),
    catalog!("en-x-engwish", "config.ftl"),
    catalog!("en-x-engwish", "details.ftl"),
    catalog!("en-x-engwish", "download.ftl"),
    catalog!("en-x-engwish", "epic.ftl"),
    catalog!("en-x-engwish", "error.ftl"),
    catalog!("en-x-engwish", "files.ftl"),
    catalog!("en-x-engwish", "gog.ftl"),
    catalog!("en-x-engwish", "gog-folder.ftl"),
    catalog!("en-x-engwish", "gog-galaxy.ftl"),
    catalog!("en-x-engwish", "gog-package.ftl"),
    catalog!("en-x-engwish", "gog-update.ftl"),
    catalog!("en-x-engwish", "heroic.ftl"),
    catalog!("en-x-engwish", "heroic-args.ftl"),
    catalog!("en-x-engwish", "import.ftl"),
    catalog!("en-x-engwish", "keys.ftl"),
    catalog!("en-x-engwish", "launch.ftl"),
    catalog!("en-x-engwish", "leftover.ftl"),
    catalog!("en-x-engwish", "library.ftl"),
    catalog!("en-x-engwish", "list.ftl"),
    catalog!("en-x-engwish", "operation.ftl"),
    catalog!("en-x-engwish", "portable.ftl"),
    catalog!("en-x-engwish", "prefix.ftl"),
    catalog!("en-x-engwish", "process.ftl"),
    catalog!("en-x-engwish", "roms.ftl"),
    catalog!("en-x-engwish", "runners.ftl"),
    catalog!("en-x-engwish", "snapshot.ftl"),
    catalog!("en-x-engwish", "steam.ftl"),
    catalog!("en-x-engwish", "supervisor.ftl"),
    catalog!("en-x-engwish", "target.ftl"),
    catalog!("en-x-engwish", "trash.ftl"),
    catalog!("en-x-engwish", "validate.ftl"),
];

static ENGLISH: LazyLock<Messages> = LazyLock::new(|| Messages::new(wineo_l10n::EN_US, CATALOGS));

/// The sentence `id`, with named arguments: `text!("core-trash-canceled")`,
/// `text!("core-trash-id-invalid", id, dir = &entry.dir)`. A name on its own
/// is the variable of that name. Arguments are borrowed, like `format!`'s.
macro_rules! text {
    ($id:literal $(, $name:ident $(= $value:expr)?)* $(,)?) => {
        $crate::text::Text::new(
            $id,
            vec![$((
                stringify!($name),
                $crate::text::ToArg::to_arg(&$crate::text::text!(@value $name $(= $value)?)),
            )),*],
        )
    };
    (@value $name:ident) => { $name };
    (@value $name:ident = $value:expr) => { $value };
}
pub(crate) use text;

/// Returns a `text!` as the error.
macro_rules! fail {
    ($($text:tt)+) => {
        return Err($crate::text::text!($($text)+).into())
    };
}
pub(crate) use fail;

/// One sentence of core's. It prints as English. Boxed, since most errors
/// hold one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text(Box<Words>);

/// What a `Text` holds, apart so that a report can carry it whole while a
/// `Text` anywhere else serializes as its English.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Words {
    Plain(String),
    Named {
        id: Cow<'static, str>,
        args: Vec<(Cow<'static, str>, Arg)>,
    },
}

/// One argument of a `Text`.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arg {
    /// A name, a number's digits, or anything else shown as it is.
    Word(String),
    Path(PathBuf),
    Count(u64),
    /// A byte count, written out as a size when it's worded.
    Size(u64),
    /// A count that can be big, its digits in threes as the language writes
    /// them.
    Grouped(u64),
    #[doc(hidden)]
    Text(Nested),
    #[doc(hidden)]
    Message(Parts),
    List {
        items: Vec<Arg>,
        /// The message between every two, never one around them, so a long
        /// list stays as flat as a short one.
        between: Nested,
        /// What goes there instead before the last item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ending: Option<Box<Ending>>,
    },
    /// Each on a new line, so the message has them at its very end.
    Lines(Vec<Arg>),
}

/// How a list that says "and" or "or" once ends.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ending {
    /// Before the last of three or more.
    last: Nested,
    /// Between the only two.
    pair: Nested,
}

/// A `Text` inside another.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Nested(Words);

/// A number that only picks a plural form. The digits a message shows are an
/// argument of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count(u64);

/// A number a message shows in the way its language writes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Number(Arg);

/// `items` with a message between every two: `list(&names,
/// text!("core-list-comma"))`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List(Arg);

pub(crate) fn list<T: ToArg>(items: &[T], between: Text) -> List {
    List(Arg::List {
        items: items.iter().map(ToArg::to_arg).collect(),
        between: between.into(),
        ending: None,
    })
}

/// A front end's own words, worded already, as `a, b, c`.
pub fn listed(items: &[String]) -> Text {
    text!(
        "core-list-items",
        items = list(items, text!("core-list-comma"))
    )
}

/// `listed` for phrases, which may have commas in them: `a; b; c`.
pub fn listed_phrases(items: &[String]) -> Text {
    text!(
        "core-list-phrases",
        items = list(items, text!("core-list-semicolon"))
    )
}

/// `a`, `a and b`, or `a, b, and c`.
pub(crate) fn all_of<T: ToArg>(items: &[T]) -> List {
    list(items, text!("core-list-comma"))
        .ending(text!("core-list-last-and"), text!("core-list-and"))
}

/// `a`, `a or b`, or `a, b, or c`.
pub(crate) fn any_of<T: ToArg>(items: &[T]) -> List {
    list(items, text!("core-list-comma")).ending(text!("core-list-last-or"), text!("core-list-or"))
}

impl List {
    /// With `last` before the last of three or more items, and `pair`
    /// between the only two.
    fn ending(mut self, last: Text, pair: Text) -> Self {
        if let Arg::List { ending, .. } = &mut self.0 {
            *ending = Some(Box::new(Ending {
                last: last.into(),
                pair: pair.into(),
            }));
        }
        self
    }
}

impl From<Text> for Nested {
    fn from(text: Text) -> Self {
        Self(*text.0)
    }
}

/// As English, like a `Text`.
impl fmt::Display for List {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.say(Voice::English).unwrap_or_default())
    }
}

/// `items`, each on a line of its own after the sentence, which nothing
/// follows and which stands alone when there are none.
pub struct Lines<'a, T>(&'a [T]);

pub(crate) fn lines<T: ToArg>(items: &[T]) -> Lines<'_, T> {
    Lines(items)
}

/// `n`, any unsigned integer, as a message's plural selector.
pub fn count(n: impl Unsigned) -> Count {
    Count(n.widened())
}

/// `bytes` as a message shows a size, like `1.5 GiB`.
pub fn size(bytes: u64) -> Number {
    Number(Arg::Size(bytes))
}

/// `n` with its digits in threes, like `1,421`.
pub fn grouped(n: impl Unsigned) -> Number {
    Number(Arg::Grouped(n.widened()))
}

#[doc(hidden)]
pub trait Unsigned {
    fn widened(self) -> u64;
}

macro_rules! unsigned {
    ($($number:ty),+) => {
        $(impl Unsigned for $number {
            fn widened(self) -> u64 {
                self as u64
            }
        })+
    };
}
unsigned!(u8, u16, u32, u64, usize);

/// Who a sentence is worded for.
#[derive(Clone, Copy)]
enum Voice {
    /// Core's own, which always says something.
    English,
    /// A language's catalogs, where anything missing leaves the whole
    /// message unsaid, unless the language is built on English.
    In(&'static Language),
}

impl Text {
    /// `text!` is how a sentence is made, so the guard over its ids and
    /// arguments sees every one.
    pub(crate) fn new(id: &'static str, args: Vec<(&'static str, Arg)>) -> Self {
        Self(Box::new(Words::Named {
            id: id.into(),
            args: args
                .into_iter()
                .map(|(name, arg)| (name.into(), arg))
                .collect(),
        }))
    }

    /// Text from outside wineo, like the system's or another program's, or a
    /// name, which stays as it is in every language. A sentence of wineo's own
    /// is a `text!`: a check finds an English string given to this.
    pub fn plain(text: impl Into<String>) -> Self {
        Self(Box::new(Words::Plain(text.into())))
    }

    /// Whether `other` is one of this sentence's arguments.
    fn quotes(&self, other: &Self) -> bool {
        match &*self.0 {
            Words::Plain(_) => false,
            Words::Named { args, .. } => {
                let other = other.to_arg();
                args.iter().any(|(_, arg)| *arg == other)
            }
        }
    }
}

impl Words {
    fn say(&self, voice: Voice) -> Option<String> {
        let (id, args) = match self {
            Self::Plain(text) => return Some(text.clone()),
            Self::Named { id, args } => (id, args),
        };
        let mut values = FluentArgs::with_capacity(args.len());
        for (name, arg) in args {
            match arg {
                Arg::Count(count) => values.set(name.as_ref(), *count),
                arg => values.set(name.as_ref(), arg.say(voice)?),
            }
        }
        match voice {
            Voice::In(language) => wineo_l10n::message_in(language, id, &values).or_else(|| {
                // The rest of such a language is this same English, so a
                // message in two of them is no mix.
                language
                    .partial
                    .then(|| ENGLISH.format(id, &values))
                    .flatten()
            }),
            Voice::English => Some(
                ENGLISH
                    .format(id, &values)
                    .unwrap_or_else(|| bare(id, args)),
            ),
        }
    }
}

/// A sentence core's own English can't word: its id and every argument, so
/// no fact is lost.
fn bare(id: &str, args: &[(Cow<'static, str>, Arg)]) -> String {
    let args: Vec<String> = args
        .iter()
        .map(|(name, arg)| {
            let value = arg.say(Voice::English).unwrap_or_default();
            format!("{name}: {value}")
        })
        .collect();
    if args.is_empty() {
        id.to_owned()
    } else {
        format!("{id} ({})", args.join(", "))
    }
}

impl Arg {
    fn say(&self, voice: Voice) -> Option<String> {
        match self {
            Self::Word(word) => Some(word.clone()),
            Self::Path(path) => Some(path.display().to_string()),
            Self::Count(count) => Some(count.to_string()),
            Self::Size(bytes) => Some(match voice {
                Voice::English => crate::units::size(*bytes),
                Voice::In(language) => shared::size_in(language, *bytes),
            }),
            Self::Grouped(n) => Some(shared::count_in(
                match voice {
                    Voice::English => wineo_l10n::EN_US,
                    Voice::In(language) => language,
                },
                *n,
            )),
            Self::Text(text) => text.0.say(voice),
            Self::Message(message) => message.say(voice),
            Self::List {
                items,
                between,
                ending,
            } => {
                let items: Option<Vec<String>> = items.iter().map(|item| item.say(voice)).collect();
                let items = items?;
                match (items.as_slice(), ending) {
                    ([] | [_], _) => Some(items.concat()),
                    ([first, last], Some(ending)) => {
                        Some([first, &*ending.pair.0.say(voice)?, last].concat())
                    }
                    ([rest @ .., last], Some(ending)) => {
                        let rest = rest.join(&between.0.say(voice)?);
                        Some([&*rest, &*ending.last.0.say(voice)?, last].concat())
                    }
                    (items, None) => Some(items.join(&between.0.say(voice)?)),
                }
            }
            Self::Lines(items) => {
                let mut lines = String::new();
                for item in items {
                    lines.push('\n');
                    lines.push_str(&item.say(voice)?);
                }
                Some(lines)
            }
        }
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.say(Voice::English).unwrap_or_default())
    }
}

/// `fail!` returns one as an error.
impl std::error::Error for Text {}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// What `text!` takes as an argument.
#[doc(hidden)]
pub trait ToArg {
    fn to_arg(&self) -> Arg;
}

impl<T: ToArg + ?Sized> ToArg for &T {
    fn to_arg(&self) -> Arg {
        (**self).to_arg()
    }
}

impl ToArg for str {
    fn to_arg(&self) -> Arg {
        Arg::Word(self.to_owned())
    }
}

impl ToArg for String {
    fn to_arg(&self) -> Arg {
        self.as_str().to_arg()
    }
}

impl ToArg for Path {
    fn to_arg(&self) -> Arg {
        Arg::Path(self.to_owned())
    }
}

impl ToArg for PathBuf {
    fn to_arg(&self) -> Arg {
        self.as_path().to_arg()
    }
}

impl ToArg for Count {
    fn to_arg(&self) -> Arg {
        Arg::Count(self.0)
    }
}

impl ToArg for Number {
    fn to_arg(&self) -> Arg {
        self.0.clone()
    }
}

impl ToArg for Text {
    fn to_arg(&self) -> Arg {
        Arg::Text(Nested((*self.0).clone()))
    }
}

impl ToArg for Message {
    fn to_arg(&self) -> Arg {
        Arg::Message(self.parts().clone())
    }
}

impl ToArg for List {
    fn to_arg(&self) -> Arg {
        self.0.clone()
    }
}

impl<T: ToArg> ToArg for Lines<'_, T> {
    fn to_arg(&self) -> Arg {
        Arg::Lines(self.0.iter().map(ToArg::to_arg).collect())
    }
}

/// A number is its digits, never Fluent's idea of them.
macro_rules! digits {
    ($($number:ty),+) => {
        $(impl ToArg for $number {
            fn to_arg(&self) -> Arg {
                Arg::Word(self.to_string())
            }
        })+
    };
}
digits!(u8, u16, u32, u64, usize, i32, i64);

/// `message` in a language that has only `catalog`, which shows its English
/// when any part of it isn't there.
#[cfg(test)]
pub(crate) fn said_in(catalog: &'static str, message: impl Into<Message>) -> String {
    const TAG: &str = "en-x-pseudo";
    let message = message.into();
    wineo_l10n::with_catalog(TAG, catalog, || {
        message.worded(wineo_l10n::find(TAG).unwrap()).whole()
    })
}

#[cfg(test)]
mod tests;
