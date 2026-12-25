use std::collections::BTreeSet;
use std::sync::Arc;

use fluent_bundle::FluentArgs;

use crate::bundles::{Bundle, format, parse, plain_bundle};
use crate::{Catalog, Language, arguments};

/// One language's messages on their own, apart from the registry: no lock,
/// no active language, and no falling back. Core words its English with one,
/// so it works before any front end has registered anything.
pub struct Messages(Bundle);

impl Messages {
    /// The messages of the `catalogs` tagged `language`.
    pub fn new(language: &Language, catalogs: &[Catalog]) -> Self {
        let mut bundle = plain_bundle(language);
        for catalog in catalogs
            .iter()
            .filter(|catalog| catalog.tag == language.tag)
        {
            // A duplicate id keeps the first; the guard tests report it.
            let _ = bundle.add_resource(Arc::new(parse(catalog.source)));
        }
        Self(bundle)
    }

    /// The message `id`, or None when it's missing or can't be filled in.
    pub fn format(&self, id: &str, args: &FluentArgs) -> Option<String> {
        format(&self.0, id, Some(args))
    }

    /// The names of the arguments `id` takes, or None when there's no such
    /// message.
    pub fn arguments(&self, id: &str) -> Option<BTreeSet<String>> {
        let mut found = BTreeSet::new();
        arguments::of_pattern(self.0.get_message(id)?.value()?, &mut found);
        Some(found)
    }

    #[cfg(feature = "check")]
    pub(crate) fn has(&self, id: &str) -> bool {
        self.0.has_message(id)
    }
}
