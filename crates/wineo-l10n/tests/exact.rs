//! A process of its own, since registering a catalog is for all of it.

use wineo_l10n::{Catalog, FluentArgs, find, message_in, message_named, register, with_language};

#[test]
fn a_registered_message_is_looked_up_in_one_language_alone() {
    register(&[Catalog {
        tag: "en-US",
        file: "en-US/own.ftl",
        source: "only-english = Here\n",
    }]);
    let none = FluentArgs::new();
    let exact = |tag: &str| message_in(find(tag).unwrap(), "only-english", &none);
    assert_eq!(exact("en-US").as_deref(), Some("Here"));
    assert_eq!(exact("en-x-pirate"), None);
    // The lookup front ends use does fall back.
    let named = with_language("en-x-pirate", || message_named("only-english", &none));
    assert_eq!(named.as_deref(), Some("Here"));
}
