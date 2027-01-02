//! The terminal's catalogs and which language it prints in. `main` resolves
//! the language before clap parses, from the folder a scan for `--portable`
//! finds, so `--help` speaks it and the supervisor and completion stay
//! English, and again after parsing when clap read a different folder.

use std::sync::{Arc, Once};

use wineo_core::paths::Paths;
use wineo_core::text::{Message, Text, Worded};
use wineo_l10n::{Catalog, catalog};

use crate::commands::FinishHint;

pub(crate) const CATALOGS: &[Catalog] = &[
    catalog!("en-US", "frame.ftl"),
    catalog!("en-US", "words.ftl"),
    catalog!("en-US", "art.ftl"),
    catalog!("en-US", "builds.ftl"),
    catalog!("en-US", "config.ftl"),
    catalog!("en-US", "copies.ftl"),
    catalog!("en-US", "details.ftl"),
    catalog!("en-US", "environments.ftl"),
    catalog!("en-US", "epic.ftl"),
    catalog!("en-US", "gog.ftl"),
    catalog!("en-US", "help.ftl"),
    catalog!("en-US", "import.ftl"),
    catalog!("en-US", "library.ftl"),
    catalog!("en-US", "new.ftl"),
    catalog!("en-US", "picker.ftl"),
    catalog!("en-US", "prompt.ftl"),
    catalog!("en-US", "run.ftl"),
    catalog!("en-US", "setup.ftl"),
    catalog!("en-US", "status.ftl"),
    catalog!("en-US", "update.ftl"),
    catalog!("en-US", "validate.ftl"),
    catalog!("en-US", "wizard.ftl"),
    catalog!("en-GB", "art.ftl"),
    catalog!("en-GB", "builds.ftl"),
    catalog!("en-GB", "config.ftl"),
    catalog!("en-GB", "copies.ftl"),
    catalog!("en-GB", "gog.ftl"),
    catalog!("en-GB", "help.ftl"),
    catalog!("en-GB", "import.ftl"),
    catalog!("en-GB", "library.ftl"),
    catalog!("en-GB", "new.ftl"),
    catalog!("en-GB", "run.ftl"),
    catalog!("en-GB", "setup.ftl"),
    catalog!("en-GB", "update.ftl"),
    catalog!("en-GB", "validate.ftl"),
    catalog!("en-x-pirate", "frame.ftl"),
    catalog!("en-x-pirate", "words.ftl"),
    catalog!("en-x-pirate", "art.ftl"),
    catalog!("en-x-pirate", "builds.ftl"),
    catalog!("en-x-pirate", "config.ftl"),
    catalog!("en-x-pirate", "copies.ftl"),
    catalog!("en-x-pirate", "details.ftl"),
    catalog!("en-x-pirate", "environments.ftl"),
    catalog!("en-x-pirate", "epic.ftl"),
    catalog!("en-x-pirate", "gog.ftl"),
    catalog!("en-x-pirate", "help.ftl"),
    catalog!("en-x-pirate", "import.ftl"),
    catalog!("en-x-pirate", "library.ftl"),
    catalog!("en-x-pirate", "new.ftl"),
    catalog!("en-x-pirate", "picker.ftl"),
    catalog!("en-x-pirate", "prompt.ftl"),
    catalog!("en-x-pirate", "run.ftl"),
    catalog!("en-x-pirate", "setup.ftl"),
    catalog!("en-x-pirate", "status.ftl"),
    catalog!("en-x-pirate", "update.ftl"),
    catalog!("en-x-pirate", "validate.ftl"),
    catalog!("en-x-pirate", "wizard.ftl"),
    catalog!("en-x-bard", "frame.ftl"),
    catalog!("en-x-bard", "words.ftl"),
    catalog!("en-x-bard", "art.ftl"),
    catalog!("en-x-bard", "builds.ftl"),
    catalog!("en-x-bard", "config.ftl"),
    catalog!("en-x-bard", "copies.ftl"),
    catalog!("en-x-bard", "details.ftl"),
    catalog!("en-x-bard", "environments.ftl"),
    catalog!("en-x-bard", "epic.ftl"),
    catalog!("en-x-bard", "gog.ftl"),
    catalog!("en-x-bard", "help.ftl"),
    catalog!("en-x-bard", "import.ftl"),
    catalog!("en-x-bard", "library.ftl"),
    catalog!("en-x-bard", "new.ftl"),
    catalog!("en-x-bard", "picker.ftl"),
    catalog!("en-x-bard", "prompt.ftl"),
    catalog!("en-x-bard", "run.ftl"),
    catalog!("en-x-bard", "setup.ftl"),
    catalog!("en-x-bard", "status.ftl"),
    catalog!("en-x-bard", "update.ftl"),
    catalog!("en-x-bard", "validate.ftl"),
    catalog!("en-x-bard", "wizard.ftl"),
    catalog!("en-x-engwish", "frame.ftl"),
    catalog!("en-x-engwish", "words.ftl"),
    catalog!("en-x-engwish", "art.ftl"),
    catalog!("en-x-engwish", "builds.ftl"),
    catalog!("en-x-engwish", "config.ftl"),
    catalog!("en-x-engwish", "copies.ftl"),
    catalog!("en-x-engwish", "details.ftl"),
    catalog!("en-x-engwish", "environments.ftl"),
    catalog!("en-x-engwish", "epic.ftl"),
    catalog!("en-x-engwish", "gog.ftl"),
    catalog!("en-x-engwish", "help.ftl"),
    catalog!("en-x-engwish", "import.ftl"),
    catalog!("en-x-engwish", "library.ftl"),
    catalog!("en-x-engwish", "new.ftl"),
    catalog!("en-x-engwish", "picker.ftl"),
    catalog!("en-x-engwish", "prompt.ftl"),
    catalog!("en-x-engwish", "run.ftl"),
    catalog!("en-x-engwish", "setup.ftl"),
    catalog!("en-x-engwish", "status.ftl"),
    catalog!("en-x-engwish", "update.ftl"),
    catalog!("en-x-engwish", "validate.ftl"),
    catalog!("en-x-engwish", "wizard.ftl"),
];

static REGISTERED: Once = Once::new();

/// Adds the terminal's catalogs and core's. `main` calls it before resolving; `tr!`
/// calls it too, for unit tests, which never run `main`. Only the first call
/// does anything.
pub(crate) fn register() {
    REGISTERED.call_once(|| {
        wineo_l10n::register(&[CATALOGS, wineo_core::text::CATALOGS].concat());
        #[cfg(test)]
        wineo_l10n::register(&[testing_tests::CATALOG]);
    });
}

/// The message `id` in the active language, like `wineo_l10n::tr!`, with the
/// terminal's catalogs registered first. Call sites name it `tr!`, which the
/// guard tests find.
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

/// `items`, names or the terminal's own words, as `a, b, c`.
pub(crate) fn list(items: &[impl AsRef<str>]) -> String {
    let items: Vec<String> = items.iter().map(|item| item.as_ref().to_owned()).collect();
    text(&wineo_core::text::listed(&items))
}

/// `rest` and then `last` behind the joining `word`, like `a, b, and c`.
pub(crate) fn ending_in(rest: &[&str], word: &str, last: &str) -> String {
    let last = format!("{word} {last}");
    let mut items = rest.to_vec();
    items.push(&last);
    list(&items)
}

/// The terminal's own sentence with several parts in it, all in English when
/// one of core's has no translation. A sentence around one message, and a
/// `tr!` with one for an argument and no other words, see to that themselves.
pub(crate) fn as_one(sentence: impl Fn() -> String) -> Worded {
    Worded::as_one(|| sentence().into())
}

/// An error that's the terminal's own sentence with core's words in it, which
/// `error` words when it's shown. A plain string would stay in the language it
/// was made in, and wouldn't say that it came out in English.
pub(crate) fn told(sentence: impl Fn() -> String + Send + Sync + 'static) -> anyhow::Error {
    Said(Arc::new(sentence)).into()
}

#[derive(Clone)]
struct Said(Arc<dyn Fn() -> String + Send + Sync>);

impl Said {
    fn worded(&self) -> Worded {
        as_one(|| (self.0)())
    }
}

impl std::fmt::Debug for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Said({self})")
    }
}

/// In English, like core's errors, for `--json` and the logs.
impl std::fmt::Display for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&wineo_l10n::speaking(wineo_l10n::EN_US, || (self.0)()))
    }
}

impl std::error::Error for Said {}

/// Everything `error` says, like `{error:#}`, in the language in effect.
pub(crate) fn error(error: &anyhow::Error) -> Worded {
    below(error)()
}

/// Only the outermost thing `error` says, like `{error}`, in the language in
/// effect.
pub(crate) fn top(error: &(dyn std::error::Error + 'static)) -> Worded {
    message(&Message::top_error(error))
}

/// The terminal's own sentence around an error of core's or the system's,
/// worded when it's shown. It's always the outermost thing the error says.
#[derive(Clone)]
struct Around {
    sentence: Arc<dyn Fn() -> String + Send + Sync>,
    /// Everything the error said before.
    below: Later,
}

impl Around {
    fn worded(&self) -> Worded {
        Worded::as_one(|| (self.below)().inside(|below| format!("{}: {below}", (self.sentence)())))
    }
}

impl std::fmt::Debug for Around {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let whole = wineo_l10n::with_language("en-US", || self.worded().whole());
        write!(f, "Around({whole})")
    }
}

/// In English, like core's errors, for `--json` and the logs.
impl std::fmt::Display for Around {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&wineo_l10n::with_language("en-US", || (self.sentence)()))
    }
}

impl std::error::Error for Around {}

/// anyhow's `context` for the terminal's own sentences, which it would keep
/// in the language in effect when the error was made.
pub(crate) trait Told<T> {
    fn told(self, sentence: impl Fn() -> String + Send + Sync + 'static) -> anyhow::Result<T>;
}

impl<T, E: Into<anyhow::Error>> Told<T> for Result<T, E> {
    fn told(self, sentence: impl Fn() -> String + Send + Sync + 'static) -> anyhow::Result<T> {
        self.map_err(|error| {
            let error = error.into();
            let below = below(&error);
            error.context(Around {
                sentence: Arc::new(sentence),
                below,
            })
        })
    }
}

/// Something worded each time it's asked for, so a sentence with another of
/// core's messages in it can have both in English.
pub(crate) type Later = Arc<dyn Fn() -> Worded + Send + Sync>;

/// `said`, to be worded later.
pub(crate) fn later(said: &Message) -> Later {
    let said = said.clone();
    Arc::new(move || message(&said))
}

/// What `error` says, to be worded later. One that already holds a sentence
/// of the terminal's keeps it that way, which core's `Message` can't.
pub(crate) fn below(error: &anyhow::Error) -> Later {
    if let Some(around) = error.downcast_ref::<Around>() {
        let around = around.clone();
        return Arc::new(move || around.worded());
    }
    if let Some(unfinished) = error.downcast_ref::<FinishHint>() {
        let unfinished = unfinished.clone();
        return Arc::new(move || unfinished.worded());
    }
    if let Some(said) = error.downcast_ref::<Said>() {
        let said = said.clone();
        return Arc::new(move || said.worded());
    }
    later(&Message::of(error))
}

/// Picks and switches to the language for this run: `WINEO_LANGUAGE`, then
/// `[appearance] language` in `library.toml`, then the system locale. A
/// `library.toml` that can't be read counts as unset, without a word, since
/// the language is only cosmetic.
pub(crate) fn resolve(paths: &Paths) {
    register();
    let setting = wineo_core::library::load(paths).appearance.language;
    wineo_l10n::set_active(wineo_l10n::resolve(
        |name| std::env::var_os(name),
        setting.as_deref(),
    ));
}

/// One of core's warnings as its own line, with what must survive after it.
pub(crate) fn warning_line(warning: &Message) -> String {
    message(warning).within(|message| tr!("warning-line", message = message))
}

#[cfg(test)]
mod core_tests;
#[cfg(test)]
pub(crate) mod testing_tests;
#[cfg(test)]
mod tests;
