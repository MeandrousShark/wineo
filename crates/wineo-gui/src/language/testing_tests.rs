//! Numbers and errors in the app in the language only the tests have, which
//! writes `1,5` and `2.839` and words some messages and not others.

use wineo_core::Error;
use wineo_core::gog::package::PackageError;
use wineo_core::text::Text as CoreText;
use wineo_l10n::with_language;

use super::*;
use crate::trash_page::Outcome;

const TESTING: &str = "qaa";

pub(super) const CATALOG: Catalog = Catalog {
    tag: TESTING,
    file: "qaa/testing.ftl",
    source: include_str!("testing.ftl"),
};

fn no_space() -> Message {
    Message::of_error(&PackageError::NoSpace {
        needed: 1536,
        free: 2_411_725,
        place: "/games".into(),
    })
}

/// One with no translation.
fn unknown() -> Message {
    Message::of_error(&Error::UnknownEnvironment("hades".to_owned()))
}

fn testing<T>(f: impl FnOnce() -> T) -> T {
    register();
    with_language(TESTING, f)
}

const UNKNOWN: &str = "environment `hades` does not exist";
const SPACE: &str = "Zu wenig Platz: 1,5 KiB, frei 2,3 MiB auf /games.";

#[test]
fn an_error_with_no_translation_takes_the_apps_sentence_to_english() {
    let failed = |error: Message| Outcome {
        id: "1".to_owned(),
        name: CoreText::plain("hades"),
        result: Err(error),
    };
    testing(|| {
        assert_eq!(
            failed(no_space()).label(),
            format!("hades (1) nicht gelöscht: {SPACE}")
        );
        assert_eq!(
            failed(unknown()).label(),
            format!("Failed to delete hades (1): {UNKNOWN}")
        );
    });
    // Pirate English words none of core's, and keeps its own around them.
    with_language("en-x-pirate", || {
        let said = failed(unknown()).label();
        assert_eq!(said, format!("Failed to scuttle hades (1): {UNKNOWN}"));
    });
}

/// What an entry nothing names is called is core's too, and has no
/// translation here.
#[test]
fn a_name_from_core_goes_with_the_sentence_it_is_in() {
    let named = Outcome {
        id: "1".to_owned(),
        name: wineo_core::text::listed(&["a".to_owned(), "b".to_owned()]),
        result: Err(no_space()),
    };
    testing(|| {
        assert_eq!(
            named.label(),
            format!("Failed to delete a, b (1): {}", no_space())
        );
    });
}

#[test]
fn each_way_of_framing_an_error_is_in_one_language() {
    let step = |line: String| tr!("downloads-step", index = 1, count = 2, line = line);
    let (told, untold) = (Saying::from(no_space()), Saying::from(unknown()));
    let own = || Saying::said(|| tr!("artwork-image-invalid"));
    let around = |error: anyhow::Error| Saying::of(&Err::<(), _>(error).told(own).unwrap_err());
    testing(|| {
        assert_eq!(told.within(step), format!("1 von 2: {SPACE}"));
        assert_eq!(untold.within(step), format!("1 of 2: {UNKNOWN}"));
        // Kept for a later draw, one inside another.
        let twice = |saying: &Saying| saying.clone().framed(step).framed(step).whole();
        assert_eq!(twice(&told), format!("1 von 2: 1 von 2: {SPACE}"));
        assert_eq!(twice(&untold), format!("1 of 2: 1 of 2: {UNKNOWN}"));
        // With a sentence of the app's own before or after it.
        let hinted = |saying: &Saying| saying.clone().with_hint(own()).whole();
        assert_eq!(hinted(&told), format!("{SPACE} Bild unlesbar"));
        assert_eq!(
            hinted(&untold),
            format!("{UNKNOWN}. failed to decode the image")
        );
        assert_eq!(
            around(Error::UnknownEnvironment("hades".to_owned()).into()).whole(),
            format!("failed to decode the image: {UNKNOWN}")
        );
        // The system's words aren't wineo's to translate.
        let missing = std::fs::read("/no/such/file").unwrap_err();
        assert_eq!(
            around(missing.into()).whole(),
            "Bild unlesbar: No such file or directory (os error 2)"
        );
    });
}

/// The app's sentence with core's words made on the way, not handed in.
#[test]
fn a_kept_sentence_with_two_of_cores_messages_is_in_one_language() {
    let both = |first: Message, second: Message| {
        Saying::said(move || {
            format!(
                "{} {} {}",
                message(&first).whole(),
                message(&second).whole(),
                tr!("artwork-image-invalid")
            )
        })
    };
    testing(|| {
        let said = both(no_space(), no_space()).whole();
        assert_eq!(said, format!("{SPACE} {SPACE} Bild unlesbar"));
        for mixed in [both(no_space(), unknown()), both(unknown(), no_space())] {
            let said = mixed.whole();
            assert!(said.contains("Not enough space: needs 1.5 KiB"), "{said}");
            assert!(said.ends_with("failed to decode the image"), "{said}");
        }
    });
}

/// Its manifest is gone, which the language words, and so it can't be parsed,
/// which it doesn't.
#[test]
fn an_unreadable_entry_with_half_a_translation_is_english() {
    let (home, removed) = super::core_tests::removed("kept");
    let manifest = home.paths.trash_dir().join(&removed.id);
    std::fs::remove_file(manifest.join("manifest.toml")).unwrap();
    let snapshot = crate::trash_work::read(&home.paths).unwrap();
    let note = testing(|| {
        assert!(
            message(&snapshot.unreadable[0].reason)
                .whole()
                .ends_with("fehlt")
        );
        crate::trash_page::unreadable_note(&home.paths, &snapshot.unreadable[0])
    });
    assert!(
        note.starts_with("Can't be read (manifest.toml is missing)"),
        "{note}"
    );
    assert!(note.ends_with("its manifest can't be parsed."), "{note}");
}

#[test]
fn the_broken_library_banner_is_in_one_language() {
    let problem = wineo_core::library::Problem {
        reason: CoreText::plain("bad"),
        line: Some(3),
        newer_version: false,
    };
    let english = crate::library_states::banner_text(&problem);
    testing(|| assert_eq!(crate::library_states::banner_text(&problem), english));
}

#[test]
fn the_setup_window_question_is_worded_in_one_language() {
    // A label of core's that the test language has no words for.
    let listed = wineo_core::text::listed(&["Disco".to_owned(), "Elysium".to_owned()]);
    let label = Saying::from(listed);
    register();
    let asked = || crate::flow::gog_update::setup_question(&label);
    let english = with_language("en-US", asked);
    assert_eq!(testing(asked), english);
}
