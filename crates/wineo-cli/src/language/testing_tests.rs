//! An error is in one language, in the terminal: the one only the tests have
//! words some of its messages and not others.

use wineo_core::Error;
use wineo_core::gog::package::PackageError;
use wineo_l10n::with_language;

use super::*;
use crate::error_message;

const TESTING: &str = "qaa";

pub(super) const CATALOG: Catalog = Catalog {
    tag: TESTING,
    file: "qaa/testing.ftl",
    source: include_str!("testing.ftl"),
};

fn no_space() -> anyhow::Error {
    PackageError::NoSpace {
        needed: 1536,
        free: 2_411_725,
        place: "/games".into(),
    }
    .into()
}

/// One with no translation.
pub(crate) fn unknown() -> anyhow::Error {
    Error::UnknownEnvironment("hades".to_owned()).into()
}

pub(crate) fn testing<T>(f: impl FnOnce() -> T) -> T {
    register();
    with_language(TESTING, f)
}

/// That what `said` gives in the test language is all English, for what has a
/// sentence there around words it doesn't.
pub(crate) fn assert_all_english<T: PartialEq + std::fmt::Debug>(said: impl Fn() -> T) {
    register();
    let english = with_language("en-US", &said);
    assert_eq!(testing(said), english);
}

const UNKNOWN: &str = "environment `hades` does not exist";

#[test]
fn an_error_with_no_translation_is_english_in_the_error_line_too() {
    testing(|| {
        assert_eq!(
            error_message(&no_space()),
            "Fehler: Zu wenig Platz: 1,5 KiB, frei 2,3 MiB auf /games."
        );
        assert_eq!(error_message(&unknown()), format!("error: {UNKNOWN}"));
        let warning = |error: anyhow::Error| warning_line(&Message::of(&error));
        assert_eq!(warning(unknown()), format!("warning: {UNKNOWN}"));
        assert!(warning(no_space()).starts_with("Warnung: Zu wenig"));
    });
    // Pirate English words none of core's, and keeps its own around them.
    with_language("en-x-pirate", || {
        assert_eq!(error_message(&unknown()), format!("blunder: {UNKNOWN}"));
    });
}

/// The system's words, or another program's, aren't wineo's to translate.
#[test]
fn another_programs_text_stays_as_it_came() {
    let error = std::fs::read("/no/such/file")
        .told(|| tr!("start-binary-not-found"))
        .unwrap_err();
    testing(|| {
        assert_eq!(
            error_message(&error),
            "Fehler: Programm nicht gefunden: No such file or directory (os error 2)"
        );
    });
}

#[test]
fn the_terminals_sentence_goes_with_the_error_below_it() {
    let sentence = || tr!("start-binary-not-found");
    let untold = Err::<(), _>(unknown()).told(sentence).unwrap_err();
    let whole = Err::<(), _>(no_space()).told(sentence).unwrap_err();
    // Around one that's already around another.
    let twice = Err::<(), _>(Err::<(), _>(unknown()).told(sentence).unwrap_err())
        .told(sentence)
        .unwrap_err();
    testing(|| {
        let english = "failed to find the wineo binary";
        assert_eq!(
            error_message(&untold),
            format!("error: {english}: {UNKNOWN}")
        );
        assert_eq!(
            error_message(&twice),
            format!("error: {english}: {english}: {UNKNOWN}")
        );
        assert!(
            error_message(&whole).starts_with("Fehler: Programm nicht gefunden: Zu wenig"),
            "{}",
            error_message(&whole)
        );
    });
}

#[test]
fn a_sentence_kept_as_an_error_is_worded_when_its_shown() {
    let failed = |reason: anyhow::Error| {
        told(move || {
            error(&reason).within(|reason| tr!("update-failed", name = "hades", reason = reason))
        })
    };
    let (space, untold) = (failed(no_space()), failed(unknown()));
    testing(|| {
        assert!(error_message(&space).starts_with("Fehler: hades ging nicht: Zu wenig Platz"));
        let english = format!("Failed hades: {UNKNOWN}");
        assert_eq!(error_message(&untold), format!("error: {english}"));
        // `--json` and the logs.
        assert_eq!(format!("{untold:#}"), english);
        assert!(format!("{space:#}").contains("1.5 KiB"), "{space:#}");
    });
    // Under another sentence.
    let around = Err::<(), _>(untold)
        .told(|| tr!("start-binary-not-found"))
        .unwrap_err();
    testing(|| {
        assert_eq!(
            error_message(&around),
            format!("error: failed to find the wineo binary: Failed hades: {UNKNOWN}")
        );
    });
}

#[test]
fn a_finish_hint_goes_with_its_error() {
    let hint = |error| crate::commands::hinted(error, "wineo update hades".to_owned());
    testing(|| {
        assert_eq!(
            error_message(&hint(unknown())),
            format!("error: {UNKNOWN}. Finish it with: wineo update hades")
        );
        assert!(error_message(&hint(no_space())).ends_with("Beenden mit: wineo update hades"));
    });
}

/// One of them has a translation and the other doesn't.
#[test]
fn two_of_cores_messages_in_one_sentence_are_in_one_language() {
    let said = |name: &anyhow::Error, reason: &anyhow::Error| {
        as_one(|| {
            tr!(
                "update-failed",
                name = error(name).whole(),
                reason = error(reason).whole()
            )
        })
        .whole()
    };
    testing(|| {
        let space = "Not enough space: needs 1.5 KiB, 2.3 MiB free on /games.";
        assert_eq!(
            said(&no_space(), &unknown()),
            format!("Failed {space}: {UNKNOWN}")
        );
        assert_eq!(
            said(&unknown(), &no_space()),
            format!("Failed {UNKNOWN}: {space}")
        );
        assert!(said(&no_space(), &no_space()).contains("ging nicht: Zu wenig"));
    });
}

/// The joining of a list is core's, and the test language has none.
#[test]
fn an_unknown_genre_is_refused_in_one_language() {
    assert_all_english(|| {
        error_message(&crate::commands::details::parse_genre("opera").unwrap_err())
    });
}
