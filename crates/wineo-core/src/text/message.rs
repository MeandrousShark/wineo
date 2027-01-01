//! An error or a warning kept whole, to be worded later.

use std::error::Error as StdError;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize, Serializer};
use wineo_l10n::Language;

use super::{Arg, Text, Voice, Words, layers};
use crate::paths::{self, Paths};

/// An error or a warning, wherever its text is stored or passed on. It prints
/// and serializes as the English it was made with, and never anything else.
#[derive(Clone)]
pub struct Message(Box<Parts>);

#[doc(hidden)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parts {
    pub(super) english: String,
    /// From the outside in, only read to word another language.
    pub(super) layers: Vec<Layer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    touches: Vec<Touch>,
    /// Text that must survive, like notes no file could hold. It's in the
    /// English already; another language shows it after its own wording,
    /// which might leave it out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    excerpts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Layer {
    Text(Words),
    Message(Parts),
}

/// What was done to the finished English, for another language's wording to
/// have done to it too.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Touch {
    OneLine,
    Spaced,
    WithoutStop,
    WithoutEnd,
    /// Holds the home folder.
    Contracted(PathBuf),
}

impl Touch {
    fn apply(&self, text: &str) -> String {
        match self {
            Self::OneLine => crate::error::one_line(text),
            Self::Spaced => text.replace('\n', " "),
            Self::WithoutStop => text.trim_end_matches('.').to_owned(),
            Self::WithoutEnd => text
                .trim_end_matches(|c: char| c.is_whitespace() || c == '.')
                .to_owned(),
            Self::Contracted(home) => paths::contract_text(home, text),
        }
    }
}

/// A message in some language. It has no `Display`, so what must come last
/// can't end up in the middle of a caller's sentence: a caller says which of
/// these it wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worded {
    pub(super) text: String,
    /// What must be shown after everything else, as it is.
    pub(super) excerpt: Option<String>,
    /// What must be shown and is in the text already, as in English.
    pub(super) held: Option<String>,
    /// Whether it's in English for want of a translation, so a sentence
    /// around it has to be too.
    pub(super) fallen: bool,
}

/// A front end's own words, where core's go too.
impl From<String> for Worded {
    fn from(text: String) -> Self {
        Self {
            text,
            excerpt: None,
            held: None,
            fallen: false,
        }
    }
}

impl From<&str> for Worded {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl Worded {
    /// The message on its own, with any excerpt after it.
    pub fn whole(self) -> String {
        self.within(|text| text)
    }

    /// The message inside a sentence of the caller's own, with any excerpt
    /// after that sentence. Around one that fell back to English, `sentence`
    /// runs in English, here and in the others like this, so it words
    /// everything it uses itself.
    pub fn within(self, sentence: impl FnOnce(String) -> String) -> String {
        let mut lines = Vec::new();
        let sentence = self.within_apart(&mut lines, sentence);
        lines.insert(0, sentence);
        lines.join("\n")
    }

    /// `within` for a caller with more to say after this sentence: any
    /// excerpt goes in `excerpts`, which it shows after everything.
    pub fn within_apart(
        self,
        excerpts: &mut Vec<String>,
        sentence: impl FnOnce(String) -> String,
    ) -> String {
        let text = self.text.clone();
        let said = if self.fallen {
            wineo_l10n::speaking(wineo_l10n::EN_US, || sentence(text))
        } else {
            sentence(text)
        };
        // A sentence can leave out its argument, and the excerpt with it.
        if !said.contains(&self.text) {
            excerpts.extend(self.held);
        }
        excerpts.extend(self.excerpt);
        said
    }

    /// `within` for a sentence that goes on into another, with what must come
    /// last still apart from it.
    pub fn inside(self, sentence: impl FnOnce(String) -> String) -> Self {
        let (held, fallen) = (self.held.clone(), self.fallen);
        let mut excerpts = Vec::new();
        let text = self.within_apart(&mut excerpts, sentence);
        // Left out of the sentence, it's the excerpt from here on.
        let held = held.filter(|held| !excerpts.contains(held));
        Self {
            text,
            excerpt: joined(excerpts),
            held,
            fallen,
        }
    }

    /// What `sentence` makes of several messages, all in English when any of
    /// them fell back to it. `tr!` sees to its own words, so this is for a
    /// sentence with other translated words in it.
    pub fn as_one(sentence: impl Fn() -> Self) -> Self {
        let before = wineo_l10n::fallen();
        let said = sentence();
        if wineo_l10n::fallen() == before {
            return said;
        }
        Self {
            fallen: true,
            ..wineo_l10n::speaking(wineo_l10n::EN_US, sentence)
        }
    }

    /// On one line, all but what comes last.
    pub fn one_line(mut self) -> Self {
        self.text = crate::error::one_line(self.text);
        self
    }

    /// With paths in the home folder as `~`, all but what comes last.
    /// Through `inside`, a changed path would read as the text left out, and
    /// an excerpt already in it would be shown again.
    pub fn contracted(mut self, paths: &Paths) -> Self {
        self.text = paths.contract_text(&self.text);
        self
    }

    /// Each on a line of its own, with every excerpt after them all.
    pub fn lines(lines: impl IntoIterator<Item = Self>) -> Self {
        let (mut texts, mut excerpts, mut held) = (Vec::new(), Vec::new(), Vec::new());
        let mut fallen = false;
        for line in lines {
            fallen |= line.fallen;
            texts.push(line.text);
            excerpts.extend(line.excerpt);
            held.extend(line.held);
        }
        Self {
            text: texts.join("\n"),
            excerpt: joined(excerpts),
            held: joined(held),
            fallen,
        }
    }
}

fn joined(excerpts: Vec<String>) -> Option<String> {
    (!excerpts.is_empty()).then(|| excerpts.join("\n"))
}

impl Message {
    /// Everything `error` says, as `{error:#}` does.
    pub fn of(error: &anyhow::Error) -> Self {
        Self::new(format!("{error:#}"), layers::of(error))
    }

    /// Only the outermost thing `error` says, as `{error}` does.
    pub fn top(error: &anyhow::Error) -> Self {
        Self::new(error.to_string(), layers::top(error))
    }

    /// `of` for an error that isn't anyhow's, as `error::chain` shows it.
    /// Making one of anyhow's from it first would hide what was put around
    /// it.
    pub fn of_error(error: &(dyn StdError + 'static)) -> Self {
        Self::new(crate::error::chain(error), layers::of_error(error))
    }

    /// `top` for an error that isn't anyhow's.
    pub fn top_error(error: &(dyn StdError + 'static)) -> Self {
        Self::new(error.to_string(), layers::top_error(error))
    }

    fn new(english: String, layers: Vec<Layer>) -> Self {
        Self::from_parts(Parts {
            english,
            layers,
            touches: Vec::new(),
            excerpts: Vec::new(),
        })
    }

    pub(super) fn from_parts(parts: Parts) -> Self {
        Self(Box::new(parts))
    }

    pub(super) fn parts(&self) -> &Parts {
        &self.0
    }

    /// Adds `excerpt` on lines of its own, where no translation can lose it.
    pub(crate) fn with_excerpt(mut self, excerpt: &str) -> Self {
        self.0.english = format!("{}\n{excerpt}", self.0.english);
        self.0.excerpts.push(excerpt.to_owned());
        self
    }

    /// On one line, with every run of whitespace a single space.
    pub fn one_line(self) -> Self {
        self.touched(Touch::OneLine)
    }

    /// With each newline a space.
    pub fn spaced(self) -> Self {
        self.touched(Touch::Spaced)
    }

    /// Without its final full stops, for a sentence that goes on.
    pub fn without_stop(self) -> Self {
        self.touched(Touch::WithoutStop)
    }

    /// `without_stop`, and without the whitespace around them.
    pub fn without_end(self) -> Self {
        self.touched(Touch::WithoutEnd)
    }

    /// With paths in the home folder as `~`, as `Paths::contract_text` does.
    pub fn contracted(self, paths: &Paths) -> Self {
        self.touched(Touch::Contracted(paths.home().to_owned()))
    }

    fn touched(mut self, touch: Touch) -> Self {
        self.0.english = touch.apply(&self.0.english);
        self.0.touches.push(touch);
        self
    }

    /// The finished English, borrowed.
    #[cfg(test)]
    pub(crate) fn english(&self) -> &str {
        &self.0.english
    }

    /// The message in `language`, or all of it in English when any part of it
    /// can't be worded there.
    pub fn worded(&self, language: &'static Language) -> Worded {
        let parts = self.parts();
        let mut excerpts = Vec::new();
        parts.excerpts(&mut excerpts);
        let excerpt = (!excerpts.is_empty()).then(|| excerpts.join("\n"));
        // Outside text has nothing to word, but its excerpt still goes last.
        let speaks = language.core
            && language != wineo_l10n::EN_US
            && (parts.is_named() || excerpt.is_some());
        match speaks.then(|| parts.say(Voice::In(language))).flatten() {
            Some(text) => Worded {
                text,
                excerpt,
                held: None,
                fallen: false,
            },
            None => {
                if speaks {
                    wineo_l10n::fell();
                }
                Worded {
                    text: parts.english.clone(),
                    excerpt: None,
                    held: excerpt,
                    fallen: speaks,
                }
            }
        }
    }
}

impl Parts {
    pub(super) fn say(&self, voice: Voice) -> Option<String> {
        if matches!(voice, Voice::English) {
            return Some(self.english.clone());
        }
        let layers: Option<Vec<String>> = self
            .layers
            .iter()
            .map(|layer| match layer {
                Layer::Text(text) => text.say(voice),
                Layer::Message(message) => message.say(voice),
            })
            .collect();
        let text = layers?.join(": ");
        Some(
            self.touches
                .iter()
                .fold(text, |text, touch| touch.apply(&text)),
        )
    }

    /// Whether any layer is in a catalog. One that's all outside text has
    /// nothing to word.
    fn is_named(&self) -> bool {
        self.layers.iter().any(|layer| match layer {
            Layer::Text(text) => matches!(text, Words::Named { .. }),
            Layer::Message(message) => message.is_named(),
        })
    }

    /// Every excerpt in here, however deep, in the order English has them.
    fn excerpts<'a>(&'a self, found: &mut Vec<&'a str>) {
        for layer in &self.layers {
            match layer {
                Layer::Text(text) => text.excerpts(found),
                Layer::Message(message) => message.excerpts(found),
            }
        }
        found.extend(self.excerpts.iter().map(String::as_str));
    }
}

impl Words {
    fn excerpts<'a>(&'a self, found: &mut Vec<&'a str>) {
        if let Self::Named { args, .. } = self {
            for (_, arg) in args {
                arg.excerpts(found);
            }
        }
    }
}

impl Arg {
    fn excerpts<'a>(&'a self, found: &mut Vec<&'a str>) {
        match self {
            Self::Text(text) => text.0.excerpts(found),
            Self::Message(message) => message.excerpts(found),
            Self::List { items, .. } | Self::Lines(items) => {
                items.iter().for_each(|item| item.excerpts(found))
            }
            Self::Word(_) | Self::Path(_) | Self::Count(_) | Self::Size(_) | Self::Grouped(_) => {}
        }
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.english)
    }
}

/// As the English, which is what a failed test should show.
impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0.english, f)
    }
}

/// An error made from one has nothing below it: the message is all of it.
impl StdError for Message {}

impl Serialize for Message {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.english)
    }
}

impl PartialEq for Parts {
    fn eq(&self, other: &Self) -> bool {
        self.english == other.english
    }
}

impl Eq for Parts {}

/// Two messages are the same when their English is.
impl PartialEq for Message {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for Message {}

impl PartialEq<&str> for Message {
    fn eq(&self, other: &&str) -> bool {
        self.0.english == *other
    }
}

impl PartialEq<String> for Message {
    fn eq(&self, other: &String) -> bool {
        self.0.english == *other
    }
}

impl From<Text> for Message {
    fn from(text: Text) -> Self {
        Self::new(text.to_string(), vec![Layer::Text(*text.0)])
    }
}

/// What `say` puts around an anyhow error. The error's chain hides the type
/// of what's around it, and a downcast finds only the outermost of a type, so
/// each one keeps its place and the one below it.
#[derive(Debug)]
pub(super) struct Attached {
    pub(super) message: Message,
    /// How many errors the chain had below this one.
    pub(super) below: usize,
    pub(super) next: Option<Arc<Attached>>,
}

/// A context as anyhow keeps it, which it hands back by type.
#[derive(Debug, Clone)]
pub(super) struct Shared(pub(super) Arc<Attached>);

impl fmt::Display for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.message.fmt(f)
    }
}

/// `context` and `with_context` for core's own sentences.
pub trait Say<T> {
    /// Puts a sentence around the error, or makes one of nothing for a None.
    fn say<M: Into<Message>>(self, said: impl FnOnce() -> M) -> anyhow::Result<T>;
}

impl<T, E: Into<anyhow::Error>> Say<T> for Result<T, E> {
    fn say<M: Into<Message>>(self, said: impl FnOnce() -> M) -> anyhow::Result<T> {
        self.map_err(|error| {
            let error = error.into();
            let attached = Attached {
                message: said().into(),
                below: error.chain().count(),
                next: error
                    .downcast_ref::<Shared>()
                    .map(|shared| Arc::clone(&shared.0)),
            };
            error.context(Shared(Arc::new(attached)))
        })
    }
}

impl<T> Say<T> for Option<T> {
    fn say<M: Into<Message>>(self, said: impl FnOnce() -> M) -> anyhow::Result<T> {
        self.ok_or_else(|| said().into().into())
    }
}
