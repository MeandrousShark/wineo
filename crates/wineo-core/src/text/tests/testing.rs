//! Core's messages in the language only the tests have, which writes `1,5` and
//! `2.839`.

use wineo_l10n::{active, with_language};

use super::*;
use crate::gog::package::PackageError;

const TESTING: &str = "qaa";

fn testing<T>(catalog: &'static str, f: impl FnOnce() -> T) -> T {
    with_catalog(TESTING, catalog, || with_language(TESTING, f))
}

fn no_space() -> Message {
    Message::of_error(&PackageError::NoSpace {
        needed: 1536 * 1024 * 1024,
        free: 2_411_725,
        place: "/games".into(),
    })
}

#[test]
fn sizes_and_counts_are_written_as_the_language_writes_them() {
    const OWN: &str = "
core-gog-package-no-space = Zu wenig Platz: { $needed }, frei { $free } auf { $place }.
core-error-notes-too-long = Höchstens { $most } Zeichen, und das sind { $length }.
";
    let long = Message::of_error(&Error::NotesTooLong { length: 1_234_567 });
    let english = "Not enough space: needs 1.5 GiB, 2.3 MiB free on /games.";
    testing(OWN, || {
        assert_eq!(
            no_space().worded(active()).whole(),
            "Zu wenig Platz: 1,5 GiB, frei 2,3 MiB auf /games."
        );
        assert_eq!(
            long.worded(active()).whole(),
            "Höchstens 4.000 Zeichen, und das sind 1.234.567."
        );
        // The logs and JSON take core's own English, whatever shows.
        assert_eq!(no_space().to_string(), english);
        assert_eq!(
            serde_json::to_string(&no_space()).unwrap(),
            format!("{english:?}")
        );
    });
    // Without a translation the numbers are in English with the words.
    testing("", || {
        assert_eq!(no_space().worded(active()).whole(), english);
    });
    for tag in ["en-US", "en-GB", "en-x-pirate", "en-x-bard"] {
        let said = no_space().worded(find(tag).unwrap()).whole();
        assert_eq!(said, english, "{tag}");
    }
    let engwish = no_space().worded(find("en-x-engwish").unwrap()).whole();
    assert!(engwish.contains("1.5 GiB"), "{engwish}");
    assert!(engwish.contains("2.3 MiB"), "{engwish}");
}

#[test]
fn a_sentence_around_an_error_that_fell_back_is_english_too() {
    let around = |message: &Message| {
        let said = message.worded(active());
        said.within(|said| format!("{}: {said}", active().tag))
    };
    testing("", || {
        assert!(around(&no_space()).starts_with("en-US: Not enough"));
        // Further in, and through a line of several.
        let inside = no_space().worded(active()).inside(|said| said);
        let lines = Worded::lines(["a".into(), inside]).one_line();
        let text = lines.within(|said| format!("{}: {said}", active().tag));
        assert!(text.starts_with("en-US: a Not enough"), "{text}");
        assert_eq!(active().tag, TESTING);
    });
    testing("core-gog-package-no-space = Zu wenig Platz", || {
        assert_eq!(around(&no_space()), "qaa: Zu wenig Platz");
        // What another program said has no language to fall back from.
        let other = Message::from(Text::plain("No such file"));
        assert_eq!(around(&other), "qaa: No such file");
    });
    // A language that never words core's messages keeps its own around them.
    with_language("en-x-pirate", || {
        assert!(around(&no_space()).starts_with("en-x-pirate: Not enough"));
    });
}

#[test]
fn several_messages_in_one_sentence_are_all_english_when_one_is() {
    const ONE: &str = "core-trash-config-missing = KEIN";
    let (told, untold) = (text!("core-trash-config-missing"), no_space());
    let both = |second: &Message| {
        Worded::as_one(|| {
            let first = Message::from(told.clone()).worded(active()).whole();
            let second = second.worded(active()).whole();
            format!("{}, {first}, {second}", active().tag).into()
        })
    };
    testing(ONE, || {
        assert_eq!(both(&told.clone().into()).whole(), "qaa, KEIN, KEIN");
        let mixed = both(&untold);
        assert!(mixed.fallen);
        let mixed = mixed.whole();
        assert!(
            mixed.starts_with("en-US, it has no config payload, Not enough"),
            "{mixed}"
        );
    });
}
