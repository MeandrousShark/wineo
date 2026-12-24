//! The desktop app's catalogs and which language it shows. The app
//! registers its catalogs at boot, before the first frame, and switches
//! language live as the Appearance draft's Language changes.

use std::collections::HashMap;
use std::ffi::OsString;
use std::sync::Once;

use wineo_core::text::{Message, Worded};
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
pub(crate) mod sweep;
#[cfg(test)]
mod sweep_tests;
#[cfg(test)]
mod switch_tests;
#[cfg(test)]
mod tests;
