//! The desktop app's catalogs and which language it shows. The app
//! registers its catalogs at boot, before the first frame, and switches
//! language live as the Appearance draft's Language changes.

use std::collections::HashMap;
use std::ffi::OsString;
use std::sync::{Arc, Once};

use wineo_core::paths::Paths;
use wineo_core::text::{Message, Text, Worded};
use wineo_l10n::{Catalog, Language, catalog};

pub(crate) const CATALOGS: &[Catalog] = &[
    catalog!("en-US", "frame.ftl"),
    catalog!("en-US", "library.ftl"),
    catalog!("en-US", "settings.ftl"),
    catalog!("en-US", "pages.ftl"),
    catalog!("en-US", "words.ftl"),
    catalog!("en-US", "flows.ftl"),
    catalog!("en-US", "flow-stores.ftl"),
    catalog!("en-US", "flow-new.ftl"),
    catalog!("en-US", "flow-imports.ftl"),
    catalog!("en-GB", "frame.ftl"),
    catalog!("en-GB", "library.ftl"),
    catalog!("en-GB", "settings.ftl"),
    catalog!("en-GB", "pages.ftl"),
    catalog!("en-GB", "flows.ftl"),
    catalog!("en-GB", "flow-stores.ftl"),
    catalog!("en-GB", "flow-new.ftl"),
    catalog!("en-GB", "flow-imports.ftl"),
    catalog!("en-x-pirate", "frame.ftl"),
    catalog!("en-x-pirate", "library.ftl"),
    catalog!("en-x-pirate", "settings.ftl"),
    catalog!("en-x-pirate", "pages.ftl"),
    catalog!("en-x-pirate", "words.ftl"),
    catalog!("en-x-pirate", "flows.ftl"),
    catalog!("en-x-pirate", "flow-stores.ftl"),
    catalog!("en-x-pirate", "flow-new.ftl"),
    catalog!("en-x-pirate", "flow-imports.ftl"),
    catalog!("en-x-bard", "frame.ftl"),
    catalog!("en-x-bard", "library.ftl"),
    catalog!("en-x-bard", "settings.ftl"),
    catalog!("en-x-bard", "pages.ftl"),
    catalog!("en-x-bard", "words.ftl"),
    catalog!("en-x-bard", "flows.ftl"),
    catalog!("en-x-bard", "flow-stores.ftl"),
    catalog!("en-x-bard", "flow-new.ftl"),
    catalog!("en-x-bard", "flow-imports.ftl"),
    catalog!("en-x-engwish", "frame.ftl"),
    catalog!("en-x-engwish", "library.ftl"),
    catalog!("en-x-engwish", "settings.ftl"),
    catalog!("en-x-engwish", "pages.ftl"),
    catalog!("en-x-engwish", "words.ftl"),
    catalog!("en-x-engwish", "flows.ftl"),
    catalog!("en-x-engwish", "flow-stores.ftl"),
    catalog!("en-x-engwish", "flow-new.ftl"),
    catalog!("en-x-engwish", "flow-imports.ftl"),
];

/// The variable that picks a language over the setting.
pub(crate) const VARIABLE: &str = "WINEO_LANGUAGE";

static REGISTERED: Once = Once::new();

/// Adds the app's catalogs and core's. The app calls it at boot; `tr!` calls it too,
/// for tests, which never boot before their first message. Only the first
/// call does anything.
pub(crate) fn register() {
    REGISTERED.call_once(|| {
        wineo_l10n::register(&[CATALOGS, wineo_core::text::CATALOGS].concat());
        #[cfg(test)]
        wineo_l10n::register(&[testing_tests::CATALOG]);
    });
}

/// The message `id` in the language in effect, like `wineo_l10n::tr!`, with
/// the app's catalogs registered first. Call sites name it `tr!`, which the
/// guard tests find; the library's macro goes by another name in here, so
/// this definition doesn't read as a call without an id.
macro_rules! tr {
    ($($message:tt)+) => {{
        $crate::language::register();
        $crate::language::library_tr!($($message)+)
    }};
}
pub(crate) use tr;
#[doc(hidden)]
pub(crate) use wineo_l10n::tr as library_tr;

/// `message` in the language in effect, all of it or none. Only what prints
/// or draws calls this; anything before that passes the `Message` along.
pub(crate) fn message(message: &Message) -> Worded {
    register();
    message.worded(wineo_l10n::active())
}

/// One sentence of core's, in the language in effect.
pub(crate) fn text(text: &Text) -> String {
    message(&text.clone().into()).whole()
}

/// `items`, names or the app's own words, as `a, b, c`.
pub(crate) fn list(items: &[impl AsRef<str>]) -> String {
    let items: Vec<String> = items.iter().map(|item| item.as_ref().to_owned()).collect();
    text(&wineo_core::text::listed(&items))
}

/// Everything `error` says, like `{error:#}`, in the language in effect.
pub(crate) fn error(error: &anyhow::Error) -> Worded {
    Saying::of(error).worded()
}

/// Only the outermost thing `error` says, like `{error}`, in the language in
/// effect.
pub(crate) fn top(error: &(dyn std::error::Error + 'static)) -> Worded {
    message(&Message::top_error(error))
}

/// The app's own sentence with several parts in it, all in English when one of
/// core's has no translation. A sentence around one message, and a `tr!` with
/// one for an argument and no other words, see to that themselves.
pub(crate) fn as_one(sentence: impl Fn() -> String) -> String {
    Worded::as_one(|| sentence().into()).whole()
}

/// Something to show, passed along until it's drawn: the app's own words, or
/// core's, which each draw puts in the language in effect. It has no
/// `Display`, so nothing can take core's English for what the screen says.
#[derive(Debug, Clone)]
pub(crate) enum Saying {
    Own(String),
    Core(Message),
    /// With the app's own sentence after it, saying what to do.
    Hinted(Box<Self>, Box<Self>),
    /// Ended with a full stop, for one that isn't a sentence of its own.
    Stopped(Box<Self>),
    /// Each on a line of its own.
    Lines(Vec<Self>),
    /// On one line, for one of the others.
    OneLine(Box<Self>),
    /// The app's own sentence around something of core's.
    Made(Made),
}

/// A sentence each draw makes again, so the app's part and core's are always
/// in one language.
#[derive(Clone)]
pub(crate) struct Made(Arc<dyn Fn() -> Worded + Send + Sync>);

impl std::fmt::Debug for Made {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Made").field(&self.english()).finish()
    }
}

impl Made {
    fn english(&self) -> String {
        register();
        wineo_l10n::with_language("en-US", || (self.0)()).whole()
    }
}

impl Default for Saying {
    fn default() -> Self {
        Self::Own(String::new())
    }
}

impl Saying {
    /// Text that stays as it is in every language, like a name, a path, or
    /// what someone typed, or that's made for one draw and never kept. Words
    /// the app keeps go through `said`, or a switch of language leaves them as
    /// they were.
    pub(crate) fn plain(text: impl Into<String>) -> Self {
        Self::Own(text.into())
    }

    /// Everything `error` says, like `{error:#}`.
    pub(crate) fn of(error: &anyhow::Error) -> Self {
        match error.downcast_ref::<Around>() {
            Some(around) => around.saying(),
            None => Self::Core(Message::of(error)),
        }
    }

    /// Everything `error` says, for one that isn't anyhow's.
    pub(crate) fn chain(error: &(dyn std::error::Error + 'static)) -> Self {
        Self::Core(Message::of_error(error))
    }

    /// Only the outermost thing `error` says, like `{error}`.
    pub(crate) fn top(error: &(dyn std::error::Error + 'static)) -> Self {
        Self::Core(Message::top_error(error))
    }

    /// `top` for one of anyhow's.
    pub(crate) fn top_of(error: &anyhow::Error) -> Self {
        match error.downcast_ref::<Around>() {
            Some(around) => around.sentence.clone(),
            None => Self::Core(Message::top(error)),
        }
    }

    /// As an error of its own, which `of` and `top_of` give back.
    pub(crate) fn into_error(self) -> anyhow::Error {
        Around {
            sentence: self,
            below: None,
        }
        .into()
    }

    /// The app's own sentence around something of core's, which `sentence`
    /// words in the language in effect each time it's drawn.
    pub(crate) fn made(sentence: impl Fn() -> Worded + Send + Sync + 'static) -> Self {
        Self::Made(Made(Arc::new(sentence)))
    }

    /// This inside a sentence of the app's own.
    pub(crate) fn framed(
        self,
        sentence: impl Fn(String) -> String + Send + Sync + 'static,
    ) -> Self {
        Self::made(move || self.worded().inside(&sentence))
    }

    /// The app's own sentence, which each draw makes again, for one that's
    /// made away from the view.
    pub(crate) fn said(sentence: impl Fn() -> String + Send + Sync + 'static) -> Self {
        Self::made(move || sentence().into())
    }

    /// Whether there is nothing to show.
    pub(crate) fn is_empty(&self) -> bool {
        matches!(self, Self::Own(text) if text.is_empty())
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Each on a line of its own.
    pub(crate) fn lines(mut lines: Vec<Self>) -> Self {
        if lines.len() == 1 {
            lines.remove(0)
        } else {
            Self::Lines(lines)
        }
    }

    /// With `hint` after it, unless it has one already. A sentence that has
    /// its hint inside it can't be told apart here, so whoever makes that one
    /// adds no other.
    pub(crate) fn with_hint(self, hint: impl Into<Self>) -> Self {
        match self {
            Self::Hinted(..) => self,
            saying => Self::Hinted(Box::new(saying), Box::new(hint.into())),
        }
    }

    /// What it says with core's part in English, for telling what it holds
    /// or comparing two without going by a translation, and for a log. Never
    /// shown.
    pub(crate) fn english(&self) -> String {
        match self {
            Self::Own(text) => text.clone(),
            Self::Core(text) => text.to_string(),
            Self::Hinted(saying, hint) => {
                hinted(&stopped_english(&saying.english()), &hint.english())
            }
            Self::Stopped(saying) => stopped_english(&saying.english()),
            Self::Lines(lines) => lines
                .iter()
                .map(Self::english)
                .collect::<Vec<_>>()
                .join("\n"),
            Self::OneLine(saying) => wineo_core::error::one_line(saying.english()),
            Self::Made(made) => made.english(),
        }
    }

    /// With paths in the home folder as `~`.
    pub(crate) fn contracted(self, paths: &Paths) -> Self {
        match self {
            Self::Own(text) => Self::Own(paths.contract_text(&text)),
            Self::Core(text) => Self::Core(text.contracted(paths)),
            Self::Hinted(saying, hint) => Self::Hinted(
                Box::new(saying.contracted(paths)),
                Box::new(hint.contracted(paths)),
            ),
            Self::Stopped(saying) => Self::Stopped(Box::new(saying.contracted(paths))),
            Self::Lines(lines) => Self::Lines(
                lines
                    .into_iter()
                    .map(|line| line.contracted(paths))
                    .collect(),
            ),
            Self::OneLine(saying) => Self::OneLine(Box::new(saying.contracted(paths))),
            Self::Made(Made(sentence)) => {
                let paths = paths.clone();
                Self::made(move || sentence().contracted(&paths))
            }
        }
    }

    /// On one line, with every run of whitespace a single space.
    pub(crate) fn one_line(self) -> Self {
        match self {
            Self::Own(text) => Self::Own(wineo_core::error::one_line(text)),
            Self::Core(text) => Self::Core(text.one_line()),
            composed => Self::OneLine(Box::new(composed)),
        }
    }

    pub(crate) fn worded(&self) -> Worded {
        match self {
            Self::Own(text) => text.clone().into(),
            Self::Core(text) => message(text),
            Self::Hinted(saying, hint) => Worded::as_one(|| {
                saying
                    .worded()
                    .inside(|text| hinted(&stopped(&text), &hint.whole()))
            }),
            Self::Stopped(saying) => saying.worded().inside(|text| stopped(&text)),
            Self::Lines(lines) => Worded::lines(lines.iter().map(Self::worded)),
            Self::OneLine(saying) => saying.worded().one_line(),
            Self::Made(Made(sentence)) => {
                register();
                Worded::as_one(|| sentence())
            }
        }
    }

    pub(crate) fn whole(&self) -> String {
        self.worded().whole()
    }

    /// Inside a sentence of the app's own, with what must survive after it.
    pub(crate) fn within(&self, sentence: impl FnOnce(String) -> String) -> String {
        self.worded().within(sentence)
    }
}

/// The app's own sentence in an error, worded each time it's drawn. It's always
/// the outermost thing the error says, since only the app puts one there, after
/// core is done with it.
#[derive(Debug)]
struct Around {
    sentence: Saying,
    /// Everything the error said before.
    below: Option<Saying>,
}

impl Around {
    fn saying(&self) -> Saying {
        let Some(below) = self.below.clone() else {
            return self.sentence.clone();
        };
        let sentence = self.sentence.clone();
        below.framed(move |below| format!("{}: {below}", sentence.whole()))
    }
}

/// In English, for a log.
impl std::fmt::Display for Around {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.sentence.english())
    }
}

impl std::error::Error for Around {}

/// anyhow's `context` for the app's own sentences, which it would keep in the
/// language showing when the error was made.
pub(crate) trait Told<T> {
    fn told(self, sentence: impl FnOnce() -> Saying) -> anyhow::Result<T>;
}

impl<T, E: Into<anyhow::Error>> Told<T> for Result<T, E> {
    fn told(self, sentence: impl FnOnce() -> Saying) -> anyhow::Result<T> {
        self.map_err(|error| {
            let error = error.into();
            let below = Some(Saying::of(&error));
            error.context(Around {
                sentence: sentence(),
                below,
            })
        })
    }
}

/// `sentence`, which has its end, and then `hint`.
fn hinted(sentence: &str, hint: &str) -> String {
    format!("{sentence} {hint}")
}

/// `text` as a finished sentence, for another to follow it.
pub(crate) use wineo_l10n::stopped;

/// `stopped` for core's English, whatever language is in effect.
fn stopped_english(text: &str) -> String {
    let sep = if text.ends_with('.') { "" } else { "." };
    format!("{text}{sep}")
}

/// Read as the screen shows it, in the test's own language.
#[cfg(test)]
mod shown {
    use super::Saying;

    impl std::fmt::Display for Saying {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.whole())
        }
    }

    impl Saying {
        pub(crate) fn as_str(&self) -> &str {
            self
        }
    }

    impl PartialEq<str> for Saying {
        fn eq(&self, other: &str) -> bool {
            self.whole() == other
        }
    }

    impl PartialEq<&str> for Saying {
        fn eq(&self, other: &&str) -> bool {
            self.whole() == *other
        }
    }

    impl PartialEq<String> for Saying {
        fn eq(&self, other: &String) -> bool {
            self.whole() == *other
        }
    }

    impl PartialEq<Saying> for String {
        fn eq(&self, other: &Saying) -> bool {
            *self == other.whole()
        }
    }

    impl PartialEq<Saying> for &str {
        fn eq(&self, other: &Saying) -> bool {
            *self == other.whole()
        }
    }

    /// Tests read it like the string it draws. It leaks one a read, which a
    /// test run can afford.
    impl std::ops::Deref for Saying {
        type Target = str;

        fn deref(&self) -> &str {
            Box::leak(self.whole().into_boxed_str())
        }
    }
}

/// By what they say, however each was put together.
impl PartialEq for Saying {
    fn eq(&self, other: &Self) -> bool {
        self.english() == other.english()
    }
}

impl Eq for Saying {}

/// Only for tests. The app's code calls `plain`, so its own words can't become
/// text nothing rewords without it showing.
#[cfg(test)]
impl From<String> for Saying {
    fn from(text: String) -> Self {
        Self::Own(text)
    }
}

#[cfg(test)]
impl From<&str> for Saying {
    fn from(text: &str) -> Self {
        Self::Own(text.to_owned())
    }
}

impl From<Message> for Saying {
    fn from(message: Message) -> Self {
        Self::Core(message)
    }
}

impl From<Text> for Saying {
    fn from(text: Text) -> Self {
        Self::Core(text.into())
    }
}

impl<'a> iced::widget::text::IntoFragment<'a> for &Saying {
    fn into_fragment(self) -> iced::widget::text::Fragment<'a> {
        self.whole().into()
    }
}

impl<'a> iced::widget::text::IntoFragment<'a> for Saying {
    fn into_fragment(self) -> iced::widget::text::Fragment<'a> {
        self.whole().into()
    }
}

/// What text caches key on: the language in effect on this thread, which a
/// switch, `with_language`, and a test's switch all change. Registering
/// catalogs never does, since that happens before any text is made.
pub(crate) fn key() -> &'static str {
    wineo_l10n::active().tag
}

/// The environment language resolution reads, read once at boot. Tests
/// start with none, so a variable in the test run's own environment can't
/// change what they see.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Env(HashMap<String, OsString>);

impl Env {
    pub(crate) fn read() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        Self(
            std::env::vars_os()
                .filter_map(|(name, value)| Some((name.into_string().ok()?, value)))
                .collect(),
        )
    }

    #[cfg(test)]
    pub(crate) fn of(vars: &[(&str, &str)]) -> Self {
        Self(
            vars.iter()
                .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
                .collect(),
        )
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<OsString> {
        self.0.get(name).cloned()
    }

    /// Whether `WINEO_LANGUAGE` names a language this version has, so the
    /// setting can't change what shows.
    pub(crate) fn overrides(&self) -> bool {
        self.lookup(VARIABLE)
            .and_then(|value| value.into_string().ok())
            .is_some_and(|value| wineo_l10n::matching(&value).is_some())
    }
}

/// Shows `language` from now on. Tests share the process's language, so
/// there a switch only records what it would have switched to, unless the
/// test process has the language to itself.
pub(crate) fn switch(language: &'static Language) {
    #[cfg(test)]
    if !live::on() {
        live::record(language.tag);
        return;
    }
    wineo_l10n::set_active(language);
}

#[cfg(test)]
pub(crate) mod live {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, Ordering};

    static ON: AtomicBool = AtomicBool::new(false);

    thread_local! {
        static RECORDED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }

    pub(crate) fn on() -> bool {
        ON.load(Ordering::Relaxed)
    }

    /// For a child process that has the language to itself.
    pub(crate) fn turn_on() {
        ON.store(true, Ordering::Relaxed);
    }

    pub(super) fn record(tag: &'static str) {
        RECORDED.with_borrow_mut(|recorded| recorded.push(tag));
    }

    /// The switches this thread asked for since the last call.
    pub(crate) fn take() -> Vec<&'static str> {
        RECORDED.with_borrow_mut(std::mem::take)
    }
}

#[cfg(test)]
mod core_tests;
#[cfg(test)]
pub(crate) mod redraw_tests;
#[cfg(test)]
pub(crate) mod sweep;
#[cfg(test)]
mod sweep_tests;
#[cfg(test)]
mod switch_tests;
#[cfg(test)]
mod testing_tests;
#[cfg(test)]
mod tests;
