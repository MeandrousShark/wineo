use std::borrow::Cow;
use std::sync::Arc;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};

use crate::Catalog;
use crate::languages::{EN_US, LANGUAGES, Language};

pub(crate) type Bundle = FluentBundle<Arc<FluentResource>>;

/// One bundle per shipped language, in `LANGUAGES` order.
pub(crate) struct Bundles {
    bundles: Vec<Bundle>,
}

/// Messages the pseudo-locale leaves in English, since they're what a person
/// types back and a test types them as the English words.
const PSEUDO_KEEPS: &str = "answer-";

impl Bundles {
    pub(crate) fn new(catalogs: &[Catalog]) -> Self {
        let parsed: Vec<(&str, Arc<FluentResource>)> = catalogs
            .iter()
            .map(|catalog| (catalog.tag, Arc::new(parse(catalog.source))))
            .collect();
        let bundles = LANGUAGES
            .iter()
            .map(|language| {
                let mut bundle = plain_bundle(language);
                let source = if language.is_pseudo() {
                    bundle.set_transform(Some(accent));
                    EN_US.tag
                } else {
                    language.tag
                };
                for (tag, resource) in &parsed {
                    if *tag == source {
                        // A duplicate id keeps the first; the guard tests
                        // report it.
                        let _ = bundle.add_resource(Arc::clone(resource));
                    }
                }
                bundle
            })
            .collect();
        Self { bundles }
    }

    /// The message in `language`, else in `en-US`, else its id. A message
    /// that's missing or can't be filled in, like one missing an argument,
    /// counts as absent.
    pub(crate) fn format(
        &self,
        language: &Language,
        id: &str,
        args: Option<&FluentArgs>,
    ) -> String {
        self.find(language, id, args)
            .unwrap_or_else(|| id.to_owned())
    }

    /// The message in `language`, else in `en-US`, else None.
    pub(crate) fn find(
        &self,
        language: &Language,
        id: &str,
        args: Option<&FluentArgs>,
    ) -> Option<String> {
        self.exact(language, id, args).or_else(|| {
            (language != EN_US)
                .then(|| self.exact(EN_US, id, args))
                .flatten()
        })
    }

    /// The message in `language` alone, else None.
    pub(crate) fn exact(
        &self,
        language: &Language,
        id: &str,
        args: Option<&FluentArgs>,
    ) -> Option<String> {
        if !language.is_pseudo() {
            return format(&self.bundles[language.index()], id, args);
        }
        if id.starts_with(PSEUDO_KEEPS) {
            return format(&self.bundles[EN_US.index()], id, args);
        }
        format(&self.bundles[language.index()], id, args).map(|text| stretch(&text))
    }

    /// What goes wrong formatting `id` in `language` with `args`: None when
    /// it formats cleanly, else why not.
    #[cfg(feature = "check")]
    pub(crate) fn problem(
        &self,
        language: &Language,
        id: &str,
        args: &FluentArgs,
    ) -> Option<String> {
        let bundle = &self.bundles[language.index()];
        let Some(pattern) = bundle.get_message(id).and_then(|message| message.value()) else {
            return Some("has no value".to_owned());
        };
        let mut errors = Vec::new();
        let _ = bundle.format_pattern(pattern, Some(args), &mut errors);
        (!errors.is_empty()).then(|| {
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })
    }
}

/// An empty bundle for `language`, set up as every one is.
pub(crate) fn plain_bundle(language: &Language) -> Bundle {
    let mut bundle = Bundle::new_concurrent(vec![language.base()]);
    // Bidi marks are junk in a terminal and only matter for right-to-left
    // languages, which no catalog is yet.
    bundle.set_use_isolating(false);
    bundle
}

/// The message, or None when it's missing or can't be filled in.
pub(crate) fn format(bundle: &Bundle, id: &str, args: Option<&FluentArgs>) -> Option<String> {
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, args, &mut errors);
    errors.is_empty().then(|| text.into_owned())
}

/// A catalog with syntax errors still gives the messages that parsed.
pub(crate) fn parse(source: &str) -> FluentResource {
    FluentResource::try_new(source.to_owned()).unwrap_or_else(|(resource, _)| resource)
}

/// Accents the catalog's own words, never an argument's, so names and
/// numbers stay readable.
fn accent(text: &str) -> Cow<'_, str> {
    if !text.bytes().any(|byte| byte.is_ascii_alphabetic()) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.chars().map(accented).collect())
}

fn accented(c: char) -> char {
    const LOWER: [char; 26] = [
        'å', 'ƀ', 'ç', 'ð', 'é', 'ƒ', 'ĝ', 'ĥ', 'î', 'ĵ', 'ķ', 'ļ', 'ɱ', 'ñ', 'ö', 'þ', 'ǫ', 'ŕ',
        'š', 'ţ', 'û', 'ṽ', 'ŵ', 'ẋ', 'ý', 'ž',
    ];
    const UPPER: [char; 26] = [
        'Å', 'Ɓ', 'Ç', 'Ð', 'É', 'Ƒ', 'Ĝ', 'Ĥ', 'Î', 'Ĵ', 'Ķ', 'Ŀ', 'Ṁ', 'Ñ', 'Ö', 'Þ', 'Ǫ', 'Ŕ',
        'Š', 'Ţ', 'Û', 'Ṽ', 'Ŵ', 'Ẋ', 'Ý', 'Ž',
    ];
    match c {
        'a'..='z' => LOWER[usize::from(c as u8 - b'a')],
        'A'..='Z' => UPPER[usize::from(c as u8 - b'A')],
        _ => c,
    }
}

/// About 40% longer, brackets included, so a layout that only fits English
/// shows, and the brackets show where a message was cut or glued together.
fn stretch(text: &str) -> String {
    let extra = (text.chars().count() * 2).div_ceil(5);
    let tildes = "~".repeat(extra.saturating_sub(2));
    format!("[{text}{tildes}]")
}
