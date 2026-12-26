use unic_langid::LanguageIdentifier;

/// A language wineo ships a catalog for.
#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    /// The tag `library.toml` and `WINEO_LANGUAGE` name it by.
    pub tag: &'static str,
    /// Whose plural rules its messages follow. unic-langid can't parse a
    /// private-use tag like `en-x-pirate`, so those borrow their base
    /// language's.
    base: &'static str,
    /// Its name in itself, for a list a person picks from.
    pub name: &'static str,
    /// The pseudo-locale is chosen only by tag, never from a list.
    pub listed: bool,
    /// Whether it words core's messages too. Without them, core's errors and
    /// warnings show in English.
    pub core: bool,
    /// Whether it builds on American English, so its catalogs hold only what
    /// it words differently.
    pub partial: bool,
    /// The countries whose tags in its base's language get it.
    pub(crate) countries: &'static [&'static str],
}

const PSEUDO: &str = "en-x-pseudo";

pub(crate) static LANGUAGES: [Language; 6] = [
    Language {
        tag: "en-US",
        base: "en-US",
        name: "English",
        listed: true,
        core: true,
        partial: false,
        countries: &[],
    },
    Language {
        tag: "en-GB",
        base: "en-GB",
        name: "English (UK)",
        listed: true,
        core: true,
        partial: true,
        // Canada writes nearly all of these spellings too.
        countries: &["GB", "IE", "AU", "NZ", "ZA", "IN", "CA"],
    },
    Language {
        tag: "en-x-pirate",
        base: "en",
        name: "English (Pirate)",
        listed: true,
        core: false,
        partial: false,
        countries: &[],
    },
    Language {
        // A private-use subtag holds at most eight letters, which rules out
        // `shakespeare`.
        tag: "en-x-bard",
        base: "en",
        name: "English (Shakespearean)",
        listed: true,
        core: false,
        partial: false,
        countries: &[],
    },
    Language {
        tag: "en-x-engwish",
        base: "en",
        name: "English (Engwish)",
        listed: true,
        core: true,
        partial: false,
        countries: &[],
    },
    Language {
        tag: PSEUDO,
        base: "en",
        name: "Pseudo",
        listed: false,
        core: true,
        partial: false,
        countries: &[],
    },
];

/// The source catalog, and the language when nothing else matches.
pub const EN_US: &Language = &LANGUAGES[0];

impl Language {
    pub(crate) fn base(&self) -> LanguageIdentifier {
        self.base.parse().expect("the table's base tags parse")
    }

    pub(crate) fn is_pseudo(&self) -> bool {
        self.tag == PSEUDO
    }

    pub(crate) fn is_private_use(&self) -> bool {
        has_private_use(self.tag)
    }

    pub(crate) fn index(&self) -> usize {
        LANGUAGES
            .iter()
            .position(|language| language.tag == self.tag)
            .expect("every language is in the table")
    }
}

pub(crate) fn has_private_use(tag: &str) -> bool {
    tag.split(['-', '_'])
        .any(|part| part.eq_ignore_ascii_case("x"))
}

/// Every shipped language a person can pick, in the order a list shows them.
pub fn listed() -> impl Iterator<Item = &'static Language> {
    LANGUAGES.iter().filter(|language| language.listed)
}

/// The shipped language with exactly this tag, ignoring case. Unlike
/// `matching`, `en-GB` finds nothing here.
pub fn find(tag: &str) -> Option<&'static Language> {
    LANGUAGES
        .iter()
        .find(|language| language.tag.eq_ignore_ascii_case(tag))
}
