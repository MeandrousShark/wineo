//! wineo's message catalogs and which language they speak, on Fluent.
//!
//! One language is active per process. It starts as `en-US`, and the
//! library never reads the environment itself: each binary calls `resolve`
//! with its own lookup and passes the result to `set_active`. Front ends
//! embed their catalogs with `catalog!` and add them with `register`, and
//! `tr!` looks a message up in the active language.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{LazyLock, PoisonError, RwLock};

mod arguments;
mod bundles;
#[cfg(feature = "check")]
pub mod check;
mod languages;
mod messages;
mod negotiate;
pub mod shared;

pub use languages::{Checked, EN_US, Language, find, listed};
pub use messages::Messages;
pub use negotiate::{matching, resolve};

pub use fluent_bundle::{FluentArgs, FluentValue};

use bundles::Bundles;
use languages::LANGUAGES;

/// One embedded `.ftl` file for one language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Catalog {
    pub tag: &'static str,
    /// Where it came from, for the guard checks' messages.
    pub file: &'static str,
    pub source: &'static str,
}

/// Embeds `locales/<tag>/<file>` from the calling crate's directory:
/// `catalog!("en-US", "gui.ftl")`.
#[macro_export]
macro_rules! catalog {
    ($tag:literal, $file:literal) => {
        $crate::Catalog {
            tag: $tag,
            file: concat!($tag, "/", $file),
            source: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/locales/",
                $tag,
                "/",
                $file
            )),
        }
    };
}

/// The message `id` in the active language, with named arguments:
/// `tr!("library-empty")`, `tr!("import-done", count = n, title = name)`.
/// A missing message or argument falls back to `en-US`, then to the id
/// itself. The id is always a literal, so the guard checks can find it.
///
/// An argument that `fell` back to English while it was worked out has the
/// whole message in English, so an error is never half in one language.
#[macro_export]
macro_rules! tr {
    ($id:literal $(,)?) => {
        $crate::__message($id, None)
    };
    ($id:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let fallen = $crate::fallen();
        let mut args = $crate::FluentArgs::new();
        $(args.set(stringify!($name), $value);)+
        $crate::__message_since(fallen, $id, &args)
    }};
}

/// The shared words' own catalogs, which every front end has.
pub const SHARED: &[Catalog] = &[
    catalog!("en-US", "shared.ftl"),
    catalog!("en-GB", "shared.ftl"),
    catalog!("en-x-pirate", "shared.ftl"),
    catalog!("en-x-bard", "shared.ftl"),
    catalog!("en-x-engwish", "shared.ftl"),
];

/// The shared words of the language only the tests have. A front end's tests
/// register the rest of its messages.
#[cfg(feature = "check")]
const TESTING: Catalog = Catalog {
    tag: languages::TESTING,
    file: "check/testing.ftl",
    source: include_str!("check/testing.ftl"),
};

struct Registry {
    catalogs: Vec<Catalog>,
    bundles: Bundles,
}

static REGISTRY: LazyLock<RwLock<Registry>> = LazyLock::new(|| {
    #[cfg(not(feature = "check"))]
    let catalogs = SHARED.to_vec();
    #[cfg(feature = "check")]
    let catalogs = [SHARED, &[TESTING]].concat();
    RwLock::new(Registry {
        bundles: Bundles::new(&catalogs),
        catalogs,
    })
});

static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static GENERATION: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static OVERRIDE: Cell<Option<&'static Language>> = const { Cell::new(None) };
    /// How many times this thread's override changed, so caches a test
    /// builds see `with_language` the way they'd see a switch.
    static OVERRIDES: Cell<u64> = const { Cell::new(0) };
    static FALLEN: Cell<u64> = const { Cell::new(0) };
}

/// Notes that something was worded in English because the language in effect
/// can't word all of it.
pub fn fell() {
    FALLEN.set(FALLEN.get() + 1);
}

/// How many times this thread `fell` back, for a sentence to compare before
/// and after it words what goes in it.
pub fn fallen() -> u64 {
    FALLEN.get()
}

/// Adds a front end's catalogs beside the shared ones, once at startup.
/// Adding one already there does nothing.
pub fn register(catalogs: &[Catalog]) {
    let mut registry = REGISTRY.write().unwrap_or_else(PoisonError::into_inner);
    let before = registry.catalogs.len();
    for catalog in catalogs {
        if !registry.catalogs.contains(catalog) {
            registry.catalogs.push(*catalog);
        }
    }
    if registry.catalogs.len() != before {
        registry.bundles = Bundles::new(&registry.catalogs);
        GENERATION.fetch_add(1, Ordering::SeqCst);
    }
}

/// Switches the whole process to `language`. Text made before the switch
/// keeps its language; a change of `generation` says to remake it.
pub fn set_active(language: &'static Language) {
    if ACTIVE.swap(language.index(), Ordering::SeqCst) != language.index() {
        GENERATION.fetch_add(1, Ordering::SeqCst);
    }
}

/// The language `tr!` speaks on this thread: `with_language`'s while one
/// runs, else the process's.
pub fn active() -> &'static Language {
    OVERRIDE
        .get()
        .unwrap_or(&LANGUAGES[ACTIVE.load(Ordering::SeqCst)])
}

/// Changes whenever the process's language or catalogs do, or this thread's
/// `with_language` starts or ends, for caches of text to key on.
pub fn generation() -> u64 {
    GENERATION
        .load(Ordering::SeqCst)
        .wrapping_add(OVERRIDES.get())
}

/// Runs `f` with `tr!` speaking `language` on this thread only, for a
/// sentence that has to be in one language whatever the reader's is. Once it
/// ends, `generation` is what it was, so a cache of text stays good.
pub fn speaking<T>(language: &'static Language, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<&'static Language>, u64);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.set(self.0);
            OVERRIDES.set(self.1);
        }
    }
    if active() == language {
        return f();
    }
    let before = OVERRIDES.get();
    let _restore = Restore(OVERRIDE.replace(Some(language)), before);
    // Further than any count of switches gets, and its own for each language.
    OVERRIDES.set(before.wrapping_add((language.index() as u64 + 1) << 32));
    f()
}

/// Runs `f` with `tr!` speaking the shipped language `tag` on this thread
/// only, for tests, which share the process. Text made on another thread
/// meanwhile is unaffected.
///
/// # Panics
///
/// When no shipped language has exactly that tag, so a misspelled test
/// can't pass in English.
pub fn with_language<T>(tag: &str, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<&'static Language>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.set(self.0);
            OVERRIDES.set(OVERRIDES.get() + 1);
        }
    }
    let language = find(tag).unwrap_or_else(|| panic!("no shipped language {tag}"));
    let _restore = Restore(OVERRIDE.replace(Some(language)));
    OVERRIDES.set(OVERRIDES.get() + 1);
    f()
}

/// `text`, worded in the active language, as a finished sentence for another
/// to follow it. English, American or built on it, counts only a full stop as
/// an end, as it always has. The rest end in other marks too, and some in a
/// face.
pub fn stopped(text: &str) -> String {
    let english = active() == EN_US || active().partial;
    let ended =
        text.ends_with('.') || (!english && (text.ends_with(['?', '!']) || ends_in_a_face(text)));
    format!("{text}{}", if ended { "" } else { "." })
}

fn ends_in_a_face(text: &str) -> bool {
    const FACES: [&str; 10] = [
        ">w<", ":3", "uwu", "owo", "^w^", ">.<", ";w;", ";-;", "^_^", "-w-",
    ];
    text.rsplit(char::is_whitespace)
        .next()
        .is_some_and(|word| FACES.iter().any(|face| word.eq_ignore_ascii_case(face)))
}

/// The message `id` in the active language, else in `en-US`, or None when
/// neither has it. Only for ids a front end builds from a fixed tree at
/// runtime, like the terminal's `help-*` ones, which a guard test checks
/// against that tree; everything else names its message with `tr!`. `args`
/// fills what any of those messages may name, so each passes the same set.
pub fn message_named(id: &str, args: &FluentArgs) -> Option<String> {
    let registry = REGISTRY.read().unwrap_or_else(PoisonError::into_inner);
    registry.bundles.find(active(), id, Some(args))
}

/// The message `id` in `language` alone, or None when it isn't there or can't
/// be filled in, so the caller decides what stands in for it.
pub fn message_in(language: &Language, id: &str, args: &FluentArgs) -> Option<String> {
    #[cfg(feature = "check")]
    if let Some(text) = replaced(language, id, args) {
        return text;
    }
    let registry = REGISTRY.read().unwrap_or_else(PoisonError::into_inner);
    registry.bundles.exact(language, id, Some(args))
}

#[cfg(feature = "check")]
thread_local! {
    static REPLACED: std::cell::RefCell<Option<(&'static str, Messages)>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs `f` with the shipped language `tag` active on this thread, and with
/// `source`'s messages standing in for that language's in `message_in`, so a
/// test can see what a bad translation does. One with no value counts as
/// missing.
#[cfg(feature = "check")]
pub fn with_catalog<T>(tag: &'static str, source: &'static str, f: impl FnOnce() -> T) -> T {
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            REPLACED.set(None);
        }
    }
    let language = find(tag).unwrap_or_else(|| panic!("no shipped language {tag}"));
    let catalog = Catalog {
        tag: language.tag,
        file: "a test's",
        source,
    };
    let _clear = Clear;
    REPLACED.set(Some((language.tag, Messages::new(language, &[catalog]))));
    with_language(tag, f)
}

/// What `with_catalog`'s messages say for `id`, or None when they don't
/// stand in for it.
#[cfg(feature = "check")]
fn replaced(language: &Language, id: &str, args: &FluentArgs) -> Option<Option<String>> {
    REPLACED.with_borrow(|replaced| {
        let (tag, messages) = replaced.as_ref()?;
        (*tag == language.tag && messages.has(id)).then(|| messages.format(id, args))
    })
}

#[doc(hidden)]
pub fn __message(id: &str, args: Option<&FluentArgs>) -> String {
    let registry = REGISTRY.read().unwrap_or_else(PoisonError::into_inner);
    registry.bundles.format(active(), id, args)
}

#[doc(hidden)]
pub fn __message_since(fallen: u64, id: &str, args: &FluentArgs) -> String {
    let language = if self::fallen() == fallen {
        active()
    } else {
        EN_US
    };
    let registry = REGISTRY.read().unwrap_or_else(PoisonError::into_inner);
    registry.bundles.format(language, id, Some(args))
}

#[cfg(test)]
mod tests;
