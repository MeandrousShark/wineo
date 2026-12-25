//! The `gog.language` setting: a BCP 47 locale tag, and the mapping from it
//! to the installer language code GOG's product details use (`en`, `de`).
//! State files record GOG's code, never the tag.

use crate::text::Text;

/// What `gog.language` is when unset.
pub const DEFAULT: &str = "en-US";

/// A tag's language and region, normalized for comparing: the language in
/// lowercase and the region in uppercase. The rest of a tag (extlang,
/// script, variants, extensions, private use) is checked and ignored, since
/// GOG's codes don't depend on it.
struct Tag {
    language: String,
    region: Option<String>,
}

fn alpha(part: &str, len: std::ops::RangeInclusive<usize>) -> bool {
    len.contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphabetic())
}

fn alnum(part: &str, len: std::ops::RangeInclusive<usize>) -> bool {
    len.contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Parses RFC 5646's `langtag` (hyphen-separated, case-insensitive), with a 2
/// or 3 letter language and no repeated variant or extension singleton. The RFC
/// also allows 4 to 8 letter languages, which are reserved or unassigned and
/// would only let a typo like `english` through. Private-use-only (`x-...`)
/// and grandfathered tags (`i-klingon`, `en-GB-oed`) aren't `langtag`s.
fn parse(tag: &str) -> Option<Tag> {
    let parts: Vec<&str> = tag.split('-').collect();
    let mut rest = parts.iter().copied().peekable();
    let language = rest.next().filter(|part| alpha(part, 2..=3))?;
    for _ in 0..3 {
        rest.next_if(|part| alpha(part, 3..=3));
    }
    rest.next_if(|part| alpha(part, 4..=4));
    let region = rest.next_if(|part| {
        alpha(part, 2..=2) || part.bytes().all(|b| b.is_ascii_digit()) && part.len() == 3
    });
    let mut variants = Vec::new();
    while let Some(variant) = rest.next_if(|part| {
        alnum(part, 5..=8) || (alnum(part, 4..=4) && part.as_bytes()[0].is_ascii_digit())
    }) {
        if variants
            .iter()
            .any(|seen: &&str| seen.eq_ignore_ascii_case(variant))
        {
            return None;
        }
        variants.push(variant);
    }
    // An extension is a singleton and then one or more subtags of 2-8.
    let mut singletons = Vec::new();
    while let Some(singleton) =
        rest.next_if(|part| alnum(part, 1..=1) && !part.eq_ignore_ascii_case("x"))
    {
        if singletons
            .iter()
            .any(|seen: &&str| seen.eq_ignore_ascii_case(singleton))
        {
            return None;
        }
        singletons.push(singleton);
        let mut any = false;
        while rest.next_if(|part| alnum(part, 2..=8)).is_some() {
            any = true;
        }
        if !any {
            return None;
        }
    }
    if rest
        .next_if(|part| part.eq_ignore_ascii_case("x"))
        .is_some()
    {
        let mut any = false;
        while rest.next_if(|part| alnum(part, 1..=8)).is_some() {
            any = true;
        }
        if !any {
            return None;
        }
    }
    if rest.next().is_some() {
        return None;
    }
    Some(Tag {
        language: language.to_ascii_lowercase(),
        region: region.map(str::to_ascii_uppercase),
    })
}

/// What a refused value is told, after `Invalid gog.language:`.
pub const FORM_HINT: &str = "use a locale tag like en-US";

/// Checks that a tag is a well-formed locale tag, meaning an RFC 5646 `langtag`
/// with a 2 or 3 letter language and no repeated variant or extension
/// singleton. Which languages exist is not checked, since GOG decides what it
/// offers.
pub fn validate(tag: &str) -> Result<(), Text> {
    parse(tag)
        .map(drop)
        .ok_or_else(|| Text::plain(format!("Invalid gog.language: {FORM_HINT}.")))
}

/// Tags where GOG's code isn't the lowercase language subtag, as
/// (language, region, GOG code). A row with a region is checked before the
/// same language's row without one. GOG documents none of its codes; the
/// fake GOG fixtures only use `en`, so every row is a recollection to confirm
/// against real product details:
/// - unconfirmed: `zh` -> `cn`, `ja` -> `jp`, `cs` -> `cz`, `el` -> `gk`,
///   `pt-BR` -> `br`, `es-MX` and `es-419` -> `es_mx`.
const GOG_CODES: &[(&str, Option<&str>, &str)] = &[
    ("pt", Some("BR"), "br"),
    ("es", Some("MX"), "es_mx"),
    ("es", Some("419"), "es_mx"),
    ("zh", None, "cn"),
    ("ja", None, "jp"),
    ("cs", None, "cz"),
    ("el", None, "gk"),
];

/// GOG's installer language code for a locale tag, case-insensitively.
pub fn installer_code(tag: &str) -> Result<String, Text> {
    validate(tag)?;
    let tag = parse(tag).expect("validated above");
    let found = GOG_CODES.iter().find(|(language, region, _)| {
        *language == tag.language && (region.is_none() || *region == tag.region.as_deref())
    });
    Ok(found.map_or(tag.language, |(_, _, code)| (*code).to_owned()))
}

/// For each GOG code: the name Inno Setup installers usually give the
/// language in their `[Languages]` section, which `/LANG=` picks, and the
/// locale an installer runs in when the tag asked for names no region. Inno's
/// own translations use these names; GOG's installers aren't documented and
/// may name theirs differently, which is why the locale is set as well.
/// Uncertain rows, where Inno ships no official translation and installers
/// are known to vary: `cn` (`chinesesimplified`, or `chinese`), `ko`, `sv`,
/// `ro`, `th`, `ar`, `es_mx` (likely just `spanish`), and `gk`.
const INNO: &[(&str, &str, &str)] = &[
    ("en", "english", "en_US"),
    ("fr", "french", "fr_FR"),
    ("de", "german", "de_DE"),
    ("es", "spanish", "es_ES"),
    ("es_mx", "spanish", "es_MX"),
    ("it", "italian", "it_IT"),
    ("pl", "polish", "pl_PL"),
    ("ru", "russian", "ru_RU"),
    ("br", "brazilianportuguese", "pt_BR"),
    ("pt", "portuguese", "pt_PT"),
    ("jp", "japanese", "ja_JP"),
    ("cn", "chinesesimplified", "zh_CN"),
    ("ko", "korean", "ko_KR"),
    ("cz", "czech", "cs_CZ"),
    ("hu", "hungarian", "hu_HU"),
    ("nl", "dutch", "nl_NL"),
    ("tr", "turkish", "tr_TR"),
    ("uk", "ukrainian", "uk_UA"),
    ("fi", "finnish", "fi_FI"),
    ("da", "danish", "da_DK"),
    ("no", "norwegian", "nb_NO"),
    ("sv", "swedish", "sv_SE"),
    ("gk", "greek", "el_GR"),
    ("ro", "romanian", "ro_RO"),
    ("th", "thai", "th_TH"),
    ("ar", "arabic", "ar_EG"),
];

/// The Inno Setup language name for GOG's code `code`, when the table knows
/// one.
pub fn inno_language(code: &str) -> Option<&'static str> {
    INNO.iter()
        .find(|(known, _, _)| *known == code)
        .map(|(_, name, _)| *name)
}

/// The POSIX locale an installer in GOG's language `code` runs in, like
/// `fr_FR.UTF-8`: the region `tag` names when it asked for that language,
/// else the table's usual one. None for a language the table doesn't know.
pub fn posix_locale(tag: &str, code: &str) -> Option<String> {
    let (_, _, usual) = INNO.iter().find(|(known, _, _)| *known == code)?;
    let asked = parse(tag).filter(|_| installer_code(tag).is_ok_and(|asked| asked == code));
    let locale = match asked {
        Some(Tag {
            language,
            region: Some(region),
        }) if region.len() == 2 => format!("{language}_{region}"),
        _ => (*usual).to_owned(),
    };
    Some(format!("{locale}.UTF-8"))
}

/// English names of languages by their language subtag, as GOG's setup
/// programs take them in `/Language=` and `/LANG=` (`English`, `French`).
/// Only English is checked against a real setup run.
const ENGLISH_NAMES: &[(&str, &str)] = &[
    ("en", "English"),
    ("fr", "French"),
    ("de", "German"),
    ("es", "Spanish"),
    ("it", "Italian"),
    ("pl", "Polish"),
    ("ru", "Russian"),
    ("pt", "Portuguese"),
    ("ja", "Japanese"),
    ("zh", "Chinese"),
    ("ko", "Korean"),
    ("cs", "Czech"),
    ("hu", "Hungarian"),
    ("nl", "Dutch"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("fi", "Finnish"),
    ("da", "Danish"),
    ("no", "Norwegian"),
    ("nb", "Norwegian"),
    ("sv", "Swedish"),
    ("el", "Greek"),
    ("ro", "Romanian"),
    ("th", "Thai"),
    ("ar", "Arabic"),
    ("bg", "Bulgarian"),
    ("sk", "Slovak"),
];

/// The English name of the language of a Galaxy depot code like `fr-FR`,
/// or `English` for one the table doesn't know.
pub fn english_name(code: &str) -> &'static str {
    let language = code
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    ENGLISH_NAMES
        .iter()
        .find(|(known, _)| *known == language)
        .map_or("English", |(_, name)| *name)
}

#[cfg(test)]
mod tests;
