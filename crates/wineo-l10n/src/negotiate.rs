use std::ffi::OsString;

use unic_langid::LanguageIdentifier;

use crate::languages::{EN_US, LANGUAGES, Language, find, has_private_use};

/// The shipped language a tag gets: its own catalog when there is one, else
/// the one for its country (`en-AU` gets `en-GB`), else one in the same
/// language (`en-SG` gets `en-US`). A private-use tag matches only its own
/// catalog. None for a malformed tag or one nothing
/// matches. Underscores and spaces make a tag malformed, as `validate`
/// says, even though unic-langid would take them.
pub fn matching(tag: &str) -> Option<&'static Language> {
    if tag.contains(|c: char| c == '_' || c.is_whitespace()) {
        return None;
    }
    if let Some(language) = find(tag) {
        return Some(language);
    }
    if tag.is_empty() || has_private_use(tag) {
        return None;
    }
    let wanted: LanguageIdentifier = tag.parse().ok()?;
    let mut shipped = LANGUAGES
        .iter()
        .filter(|language| !language.is_private_use());
    let same_script = |base: &LanguageIdentifier| {
        wanted.script.is_none() || base.script.is_none() || wanted.script == base.script
    };
    let same_language = |language: &&Language| {
        let base = language.base();
        base.language == wanted.language && same_script(&base)
    };
    let country = wanted.region.as_ref().map(|region| region.as_str());
    shipped
        .clone()
        .find(|language| language.base() == wanted)
        .or_else(|| {
            shipped.clone().find(|language| {
                same_language(language)
                    && country.is_some_and(|country| language.countries.contains(&country))
            })
        })
        .or_else(|| shipped.find(same_language))
}

/// Which language a process shows, highest first: `WINEO_LANGUAGE`, the
/// `language` setting, the system's (gettext-style), then `en-US`. A step
/// whose tag is malformed or matches nothing moves on to the next, so a
/// setting written by a newer wineo still works here. `env` looks up an
/// environment variable; the library never reads the real environment.
pub fn resolve(env: impl Fn(&str) -> Option<OsString>, setting: Option<&str>) -> &'static Language {
    let var = |name: &str| {
        env(name)
            .and_then(|value| value.into_string().ok())
            .filter(|value| !value.is_empty())
    };
    var("WINEO_LANGUAGE")
        .as_deref()
        .and_then(matching)
        .or_else(|| setting.and_then(matching))
        .or_else(|| system(&var))
        .unwrap_or(EN_US)
}

/// As gettext picks a message language: the locale from `LC_ALL`,
/// `LC_MESSAGES`, then `LANG`, with a `LANGUAGE` list ahead of it unless the
/// locale is `C` or `POSIX`, which mean English. No locale at all is `C`, and
/// a `C` or `POSIX` entry in the list ends it in English.
pub(crate) fn system(var: &impl Fn(&str) -> Option<String>) -> Option<&'static Language> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(var)?;
    if is_c(&locale) {
        return Some(EN_US);
    }
    let listed = var("LANGUAGE").unwrap_or_default();
    listed
        .split(':')
        .filter(|entry| !entry.is_empty())
        .chain([locale.as_str()])
        .find_map(|entry| {
            if is_c(entry) {
                Some(EN_US)
            } else {
                matching(&posix_tag(entry))
            }
        })
}

fn is_c(locale: &str) -> bool {
    let name = locale.split(['.', '@']).next().unwrap_or_default();
    name == "C" || name == "POSIX"
}

/// `de_DE.UTF-8@euro` to `de-DE`.
pub(crate) fn posix_tag(locale: &str) -> String {
    locale
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .replace('_', "-")
}
