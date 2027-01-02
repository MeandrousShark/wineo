use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;

use fluent_bundle::FluentArgs;
use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::*;

fn env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let vars: HashMap<String, OsString> = vars
        .iter()
        .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
        .collect();
    move |name| vars.get(name).cloned()
}

fn resolved(vars: &[(&str, &str)], setting: Option<&str>) -> &'static str {
    resolve(env(vars), setting).tag
}

#[test]
fn nothing_set_is_us_english() {
    assert_eq!(resolved(&[], None), "en-US");
}

#[test]
fn a_posix_locale_becomes_a_tag() {
    assert_eq!(negotiate::posix_tag("de_DE.UTF-8"), "de-DE");
    assert_eq!(negotiate::posix_tag("sr_RS.UTF-8@latin"), "sr-RS");
    assert_eq!(negotiate::posix_tag("en_GB@euro"), "en-GB");
    assert_eq!(negotiate::posix_tag("fr"), "fr");
    let system = |vars: &[(&str, &str)]| {
        let env = env(vars);
        negotiate::system(&|name: &str| {
            env(name)
                .and_then(|value| value.into_string().ok())
                .filter(|value| !value.is_empty())
        })
        .map(|language| language.tag)
    };
    // The system step itself matches, rather than leaving it to the last.
    assert_eq!(system(&[("LANG", "en_GB.UTF-8@euro")]), Some("en-GB"));
    assert_eq!(system(&[("LANG", "fo_FO.UTF-8")]), None);
    assert_eq!(resolved(&[("LANG", "fo_FO.UTF-8")], None), "en-US");
    assert_eq!(
        resolved(&[("LANG", "fo_FO.UTF-8"), ("LANGUAGE", "en_GB")], None),
        "en-GB"
    );
    assert_eq!(resolved(&[("LANG", "en_GB.UTF-8@euro")], None), "en-GB");
    assert_eq!(
        resolved(
            &[("LANG", "fo_FO.UTF-8"), ("LANGUAGE", "en-x-pirate")],
            None
        ),
        "en-x-pirate"
    );
}

#[test]
fn the_locale_variables_go_in_gettexts_order() {
    let pirate_language = ("LANGUAGE", "en-x-pirate");
    assert_eq!(
        resolved(
            &[("LC_ALL", "C"), ("LANG", "fo_FO.UTF-8"), pirate_language],
            None
        ),
        "en-US"
    );
    assert_eq!(
        resolved(
            &[
                ("LC_ALL", ""),
                ("LC_MESSAGES", "C"),
                ("LANG", "fo_FO"),
                pirate_language
            ],
            None
        ),
        "en-US"
    );
    assert_eq!(
        resolved(
            &[("LC_MESSAGES", "fo_FO"), ("LANG", "C"), pirate_language],
            None
        ),
        "en-x-pirate"
    );
}

#[test]
fn c_and_posix_ignore_the_language_list() {
    for locale in ["C", "POSIX", "C.UTF-8"] {
        assert_eq!(
            resolved(&[("LANG", locale), ("LANGUAGE", "en-x-pirate")], None),
            "en-US",
            "{locale}"
        );
    }
    // No locale at all is C too.
    assert_eq!(resolved(&[("LANGUAGE", "en-x-pirate")], None), "en-US");
}

#[test]
fn the_language_list_comes_before_the_locale() {
    assert_eq!(
        resolved(
            &[("LANG", "en_US.UTF-8"), ("LANGUAGE", "fo:en-x-pirate:fr")],
            None
        ),
        "en-x-pirate"
    );
    // Entries nothing matches fall through to the locale itself.
    assert_eq!(
        resolved(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "fo::fr")], None),
        "en-US"
    );
}

#[test]
fn a_country_that_spells_the_british_way_gets_english_uk() {
    let got = |tag| matching(tag).map(|language| language.tag);
    for tag in [
        "en-GB",
        "en-gb",
        "en-Latn-GB",
        "en-CA",
        "en-IE",
        "en-AU",
        "en-NZ",
        "en-ZA",
        "en-IN",
    ] {
        assert_eq!(got(tag), Some("en-GB"), "{tag}");
    }
    for tag in ["en", "en-US", "EN-us", "en-Latn", "en-SG", "en-PH"] {
        assert_eq!(got(tag), Some("en-US"), "{tag}");
    }
    // Another language in one of those countries isn't English.
    assert_eq!(got("cy-GB"), None);
    assert_eq!(got("fr-CA"), None);

    for locale in ["en_GB.UTF-8", "en_CA.UTF-8", "en_IE@euro"] {
        assert_eq!(resolved(&[("LANG", locale)], None), "en-GB", "{locale}");
    }
    // A saved choice wins over the computer's.
    let british = [("LANG", "en_GB.UTF-8")];
    assert_eq!(resolved(&british, Some("en-US")), "en-US");
    assert_eq!(resolved(&[("LANG", "en_US.UTF-8")], Some("en-AU")), "en-GB");
}

#[test]
fn a_private_use_tag_matches_only_its_own_catalog() {
    assert_eq!(
        matching("en-x-pirate").map(|language| language.tag),
        Some("en-x-pirate")
    );
    assert_eq!(
        matching("EN-X-PIRATE").map(|language| language.tag),
        Some("en-x-pirate")
    );
    assert_eq!(matching("en-x-ninja"), None);
    assert_eq!(matching("en-GB-x-pirate"), None);
    assert_eq!(
        matching("en-x-pseudo").map(|language| language.tag),
        Some("en-x-pseudo")
    );
}

#[test]
fn each_step_wins_over_the_ones_below_it() {
    let system = ("LANG", "en_US.UTF-8");
    assert_eq!(
        resolved(&[("WINEO_LANGUAGE", "en-x-pirate"), system], Some("en-US")),
        "en-x-pirate"
    );
    assert_eq!(resolved(&[system], Some("en-x-pirate")), "en-x-pirate");
    assert_eq!(
        resolved(&[("WINEO_LANGUAGE", "en-US")], Some("en-x-pirate")),
        "en-US"
    );
}

#[test]
fn a_well_formed_tag_nothing_matches_moves_on() {
    assert_eq!(resolved(&[], Some("fo")), "en-US");
    assert_eq!(
        resolved(&[("WINEO_LANGUAGE", "fo-DK")], Some("en-x-pirate")),
        "en-x-pirate"
    );
    assert_eq!(
        resolved(
            &[("LANGUAGE", "en-x-pirate"), ("LANG", "fr_FR")],
            Some("fo")
        ),
        "en-x-pirate"
    );
}

#[test]
fn a_malformed_tag_is_ignored() {
    for bad in ["en-", "1234", "en--US", "e", "en_x_", "x-pirate", ""] {
        assert_eq!(matching(bad), None, "{bad}");
        assert_eq!(
            resolved(&[("WINEO_LANGUAGE", bad)], Some("en-x-pirate")),
            "en-x-pirate",
            "{bad}"
        );
        assert_eq!(
            resolved(&[("LANGUAGE", "en-x-pirate"), ("LANG", "fo_FO")], Some(bad)),
            "en-x-pirate",
            "{bad}"
        );
    }
}

#[test]
fn underscores_and_spaces_make_a_tag_malformed() {
    for bad in [
        "en_US",
        "en_x_pirate",
        " en-x-pirate",
        "en-US ",
        "en -US",
        "en-x-pirate\n",
    ] {
        assert_eq!(matching(bad), None, "{bad:?}");
        assert_eq!(
            resolved(&[("WINEO_LANGUAGE", bad)], Some("en-x-pirate")),
            "en-x-pirate",
            "{bad:?}"
        );
        assert_eq!(
            resolved(&[("LANGUAGE", "en-x-pirate"), ("LANG", "fo_FO")], Some(bad)),
            "en-x-pirate",
            "{bad:?}"
        );
    }
    // The system's POSIX names still convert.
    assert_eq!(
        resolved(&[("LANG", "fo_FO"), ("LANGUAGE", "en_GB")], None),
        "en-GB"
    );
    assert_eq!(
        negotiate::system(&|name: &str| (name == "LANG").then(|| "en_GB".to_owned())),
        find("en-GB")
    );
}

#[test]
fn a_c_entry_in_the_language_list_ends_it_in_english() {
    for c in ["C", "POSIX", "C.UTF-8"] {
        let list = format!("fr:{c}:en-x-pirate");
        let vars = [("LANG", "fo_FO.UTF-8"), ("LANGUAGE", list.as_str())];
        let env = env(&vars);
        let var = |name: &str| env(name).and_then(|value| value.into_string().ok());
        assert_eq!(negotiate::system(&var), Some(EN_US), "{list}");
        assert_eq!(resolve(&env, None).tag, "en-US", "{list}");
    }
    assert_eq!(
        resolved(
            &[("LANG", "fo_FO.UTF-8"), ("LANGUAGE", "fr:en-x-pirate:C")],
            None
        ),
        "en-x-pirate"
    );
}

#[test]
fn only_real_languages_are_listed() {
    let listed: Vec<(&str, &str)> = listed()
        .map(|language| (language.tag, language.name))
        .collect();
    assert_eq!(
        listed,
        [
            ("en-US", "English"),
            ("en-GB", "English (UK)"),
            ("en-x-pirate", "English (Pirate)"),
            ("en-x-bard", "English (Shakespearean)"),
            ("en-x-engwish", "English (Engwish)")
        ]
    );
    assert_eq!(
        find("en-x-pseudo").map(|language| language.listed),
        Some(false)
    );
}

const TEST_EN: Catalog = Catalog {
    tag: "en-US",
    file: "en-US/test.ftl",
    source: "greet = Hello, { $name }!\nonly-english = Only in English\nfiles = { $count ->\n    [one] { $count } file\n   *[other] { $count } files\n}\nbare = Plain text\n",
};

const TEST_PIRATE: Catalog = Catalog {
    tag: "en-x-pirate",
    file: "en-x-pirate/test.ftl",
    source: "greet = Ahoy, { $name }!\nfiles = { $count ->\n    [one] { $count } chest\n   *[other] { $count } chests\n}\nbare = Plain words, matey\n",
};

fn test_bundles() -> Bundles {
    Bundles::new(&[TEST_EN, TEST_PIRATE])
}

fn pirate() -> &'static Language {
    find("en-x-pirate").unwrap()
}

fn args(pairs: &[(&'static str, &'static str)]) -> FluentArgs<'static> {
    let mut args = FluentArgs::new();
    for (name, value) in pairs {
        args.set(*name, *value);
    }
    args
}

#[test]
fn a_message_missing_in_the_language_falls_back_to_english() {
    let bundles = test_bundles();
    assert_eq!(
        bundles.format(pirate(), "only-english", None),
        "Only in English"
    );
}

#[test]
fn a_message_missing_everywhere_falls_back_to_its_id() {
    let bundles = test_bundles();
    assert_eq!(bundles.format(pirate(), "nowhere", None), "nowhere");
    assert_eq!(bundles.format(EN_US, "nowhere", None), "nowhere");
}

#[test]
fn a_named_message_falls_back_to_english_then_to_none() {
    let bundles = test_bundles();
    assert_eq!(
        bundles.find(pirate(), "bare", None).as_deref(),
        Some("Plain words, matey")
    );
    assert_eq!(
        bundles.find(pirate(), "only-english", None).as_deref(),
        Some("Only in English")
    );
    assert_eq!(bundles.find(pirate(), "nowhere", None), None);
    assert_eq!(bundles.find(EN_US, "nowhere", None), None);
}

#[test]
fn a_missing_argument_falls_back_to_english_then_the_id() {
    let pirate_only = Catalog {
        tag: "en-x-pirate",
        file: "en-x-pirate/test.ftl",
        source: "who = Ahoy, { $captain }!\n",
    };
    let english = Catalog {
        tag: "en-US",
        file: "en-US/test.ftl",
        source: "who = Hello there!\n",
    };
    let bundles = Bundles::new(&[english, pirate_only]);
    assert_eq!(bundles.format(pirate(), "who", None), "Hello there!");
    let bundles = test_bundles();
    assert_eq!(bundles.format(pirate(), "greet", None), "greet");
    assert_eq!(bundles.format(EN_US, "greet", None), "greet");
}

#[test]
fn arguments_fill_in_without_bidi_marks() {
    let bundles = test_bundles();
    let text = bundles.format(EN_US, "greet", Some(&args(&[("name", "Ann")])));
    assert_eq!(text, "Hello, Ann!");
    assert!(!text.contains(['\u{2068}', '\u{2069}']));
    assert_eq!(
        bundles.format(pirate(), "greet", Some(&args(&[("name", "Ann")]))),
        "Ahoy, Ann!"
    );
}

#[test]
fn plurals_select_by_count() {
    let bundles = test_bundles();
    let count = |n: i64| {
        let mut args = FluentArgs::new();
        args.set("count", n);
        args
    };
    assert_eq!(bundles.format(EN_US, "files", Some(&count(1))), "1 file");
    assert_eq!(bundles.format(EN_US, "files", Some(&count(0))), "0 files");
    assert_eq!(bundles.format(EN_US, "files", Some(&count(2))), "2 files");
    assert_eq!(
        bundles.format(pirate(), "files", Some(&count(1))),
        "1 chest"
    );
    assert_eq!(
        bundles.format(pirate(), "files", Some(&count(7))),
        "7 chests"
    );
}

#[test]
fn pseudo_accents_stretches_and_brackets_english() {
    let bundles = test_bundles();
    let pseudo = find("en-x-pseudo").unwrap();
    let text = bundles.format(pseudo, "bare", None);
    assert_eq!(text, "[Þļåîñ ţéẋţ~~]");
    let greeting = bundles.format(pseudo, "greet", Some(&args(&[("name", "Ann")])));
    assert!(greeting.starts_with("[Ĥéļļö, Ann!"), "{greeting}");
    assert!(greeting.ends_with("~]"), "{greeting}");
    let source = "Hello, Ann!".chars().count();
    let length = greeting.chars().count();
    assert!(
        length * 10 >= source * 13 && length * 10 <= source * 15,
        "{greeting} isn't about 40% longer"
    );
}

#[test]
fn pseudo_leaves_answer_words_alone() {
    with_language("en-x-pseudo", || {
        assert_eq!(shared::yes(), "yes");
        assert_eq!(shared::no(), "no");
        assert!(shared::duration_hm(60).starts_with("[1 ɱ"));
    });
}

#[test]
fn tr_takes_named_arguments_of_any_kind() {
    let title = String::from("Half-Life");
    with_language("en-US", || {
        assert_eq!(tr!("ago-days", count = 1), "1 day ago");
        assert_eq!(tr!("ago-days", count = 3_u64), "3 days ago");
        assert_eq!(
            tr!("day-date", month = 9, day = title.as_str()),
            "Sep Half-Life"
        );
        assert_eq!(
            tr!("day-date", month = 9_i8, day = &title,),
            "Sep Half-Life"
        );
        assert_eq!(tr!("ago-days"), "ago-days");
    });
}

#[test]
fn the_override_stays_on_its_own_thread() {
    with_language("en-x-pirate", || {
        assert_eq!(active().tag, "en-x-pirate");
        assert_eq!(shared::yes(), "aye");
        let other = std::thread::spawn(|| (active().tag, shared::yes()))
            .join()
            .unwrap();
        assert_eq!(other, ("en-US", "yes".to_owned()));
        with_language("en-x-pseudo", || assert_eq!(active().tag, "en-x-pseudo"));
        assert_eq!(active().tag, "en-x-pirate");
    });
    assert_eq!(active().tag, "en-US");
}

#[test]
fn the_override_changes_this_threads_generation() {
    let before = generation();
    let inside = with_language("en-x-pirate", generation);
    assert_ne!(inside, before);
    let after = generation();
    assert_ne!(after, inside);
    assert_ne!(after, before);
    let nested = with_language("en-x-pirate", || {
        let outer = generation();
        let inner = with_language("en-x-pseudo", generation);
        (outer, inner, generation())
    });
    assert_ne!(nested.0, nested.1);
    assert_ne!(nested.1, nested.2);
}

#[test]
fn the_override_is_restored_after_a_panic() {
    let caught = std::panic::catch_unwind(|| with_language("en-x-pirate", || panic!("boom")));
    assert!(caught.is_err());
    assert_eq!(active().tag, "en-US");
}

#[test]
#[should_panic(expected = "no shipped language en-x-pirat")]
fn the_override_refuses_an_unknown_tag() {
    with_language("en-x-pirat", || {});
}

/// A sentence in one language inside another's page mustn't have every text
/// cache made again.
#[test]
fn speaking_another_language_leaves_the_generation_as_it_was() {
    let before = generation();
    let inside = speaking(pirate(), || {
        assert_eq!(shared::yes(), "aye");
        let nested = speaking(EN_US, || (shared::yes(), generation()));
        assert_eq!(nested.0, "yes");
        assert_ne!(nested.1, generation());
        generation()
    });
    assert_ne!(inside, before);
    assert_eq!(generation(), before);
    assert_eq!(speaking(EN_US, generation), before);
    assert_eq!(active(), EN_US);
}

const TESTING: &str = languages::TESTING;

#[test]
fn a_language_writes_numbers_with_its_own_separators() {
    let big = 3 * 1024 * 1024 * 1024 / 2;
    with_language(TESTING, || {
        assert_eq!(shared::size(big), "1,5 GiB");
        assert_eq!(shared::size(2 << 20), "2 MiB");
        assert_eq!(shared::size(1023), "1023 B");
        assert_eq!(shared::count(999), "999");
        assert_eq!(shared::count(1_234_567), "1.234.567");
    });
    // For one language while another is in effect.
    let testing = find(TESTING).unwrap();
    assert_eq!(shared::size_in(testing, big), "1,5 GiB");
    assert_eq!(shared::count_in(testing, 2839), "2.839");
    assert_eq!(shared::size(big), "1.5 GiB");
}

/// German changes none of these.
#[test]
fn every_shipped_language_before_german_writes_numbers_as_english_does() {
    for tag in ["en-US", "en-GB", "en-x-pirate", "en-x-bard", "en-x-engwish"] {
        with_language(tag, || {
            assert_eq!(shared::size(1_288_490_189), "1.2 GiB", "{tag}");
            assert_eq!(shared::size(1023 * 1024), "1023 KiB", "{tag}");
            assert_eq!(shared::count(999), "999", "{tag}");
            assert_eq!(shared::count(1_234_567), "1,234,567", "{tag}");
        });
    }
}

/// Only a translation needs checking, and none is shipped yet.
#[test]
fn only_a_language_nobody_fluent_has_read_is_unchecked() {
    let unchecked: Vec<_> = languages::LANGUAGES
        .iter()
        .filter(|language| language.is_unchecked())
        .map(|language| language.tag)
        .collect();
    assert_eq!(unchecked, [TESTING]);
}

#[test]
fn the_testing_language_is_in_no_list_and_ships_no_catalog() {
    assert!(listed().all(|language| language.tag != TESTING));
    let catalog = Catalog {
        tag: TESTING,
        file: "qaa/test.ftl",
        source: "bare = Text\n",
    };
    let english = Catalog {
        tag: "en-US",
        file: "en-US/test.ftl",
        source: "bare = Text\n",
    };
    let problems = check::catalogs(&[english, catalog]);
    assert!(
        problems.iter().any(|problem| problem.contains(TESTING)),
        "{problems:?}"
    );
}

#[test]
fn a_message_around_one_that_fell_back_is_english_too() {
    with_language("en-x-pirate", || {
        let before = fallen();
        let pirate = tr!("ago-days", count = 3);
        assert_eq!(fallen(), before);
        let english = tr!(
            "ago-days",
            count = {
                fell();
                3
            }
        );
        assert_ne!(pirate, english);
        assert_eq!(
            english,
            with_language("en-US", || tr!("ago-days", count = 3))
        );
        // Only that one.
        assert_eq!(tr!("ago-days", count = 3), pirate);
    });
}

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

#[test]
fn a_pseudo_day_label_is_bracketed_once() {
    let now = ts("2026-09-26T20:00:00Z");
    with_language("en-x-pseudo", || {
        let label = shared::day_label(now, ts("2026-09-04T09:00:00Z"), &TimeZone::UTC);
        assert!(label.starts_with("[Šéþ 4"), "{label}");
        assert_eq!(label.matches('[').count(), 1, "{label}");
        assert_eq!(label.matches(']').count(), 1, "{label}");
    });
}

#[test]
fn an_exact_lookup_never_falls_back() {
    let none = FluentArgs::new();
    let exact = |tag: &str, id: &str| message_in(find(tag).unwrap(), id, &none);
    assert_eq!(exact("en-US", "answer-yes").as_deref(), Some("yes"));
    assert_eq!(exact("en-x-pirate", "answer-yes").as_deref(), Some("aye"));
    assert_eq!(exact("en-x-pseudo", "answer-yes").as_deref(), Some("yes"));
    assert_eq!(
        exact("en-x-pseudo", "day-today").as_deref(),
        Some("[ţöðåý]")
    );
    assert_eq!(exact("en-US", "no-such-message"), None);
    // Without its argument it can't be filled in.
    assert_eq!(exact("en-x-pirate", "duration-minutes"), None);
    // Only the bundles' own lookup puts English in its place.
    let bundles = test_bundles();
    assert_eq!(bundles.exact(pirate(), "only-english", None), None);
    assert_eq!(
        bundles.find(pirate(), "only-english", None).as_deref(),
        Some("Only in English")
    );
}

#[test]
fn messages_on_their_own_need_no_registry() {
    let catalogs = [
        Catalog {
            tag: "en-x-pirate",
            file: "en-x-pirate/own.ftl",
            source: "own-greeting = Ahoy\n",
        },
        Catalog {
            tag: "en-US",
            file: "en-US/own.ftl",
            source: "own-greeting = Hello { $name }\nown-count = { $count ->\n    [one] { $a }\n   *[other] { $b }\n}\n",
        },
    ];
    let own = Messages::new(EN_US, &catalogs);
    let greeting = |args| own.format("own-greeting", &args);
    // No bidi marks around the name.
    assert_eq!(
        greeting(args(&[("name", "a {b}")])).as_deref(),
        Some("Hello a {b}")
    );
    assert_eq!(greeting(args(&[])), None);
    assert_eq!(own.format("own-other", &args(&[])), None);
    assert_eq!(
        own.arguments("own-count"),
        Some(["a", "b", "count"].map(str::to_owned).into())
    );
    assert_eq!(own.arguments("own-other"), None);
    assert_eq!(tr!("own-greeting"), "own-greeting", "nothing is registered");
}

#[test]
fn a_tests_catalog_stands_in_for_a_languages_own() {
    let none = FluentArgs::new();
    let pseudo = find("en-x-pseudo").unwrap();
    let today = || message_in(active(), "day-today", &none);
    let source = "day-today = now\nday-yesterday =\n    .gone = x\n";
    with_catalog("en-x-pseudo", source, || {
        assert_eq!(today().as_deref(), Some("now"));
        assert_eq!(message_in(pseudo, "day-yesterday", &none), None);
        // Anything it doesn't name is as ever, and so is another language.
        assert_eq!(
            message_in(pseudo, "answer-no", &none).as_deref(),
            Some("no")
        );
        assert_eq!(
            message_in(EN_US, "day-today", &none).as_deref(),
            Some("today")
        );
    });
    assert_eq!(active(), EN_US);
    assert_eq!(
        message_in(pseudo, "day-today", &none).as_deref(),
        Some("[ţöðåý]")
    );
}

#[test]
fn bad_fluent_at_runtime_falls_back_without_a_panic() {
    let english = Catalog {
        tag: "en-US",
        file: "en-US/test.ftl",
        source: "brand = { -ship } ahoy\nplain = Plain\nlater = Later\n",
    };
    let pirate = Catalog {
        tag: "en-x-pirate",
        file: "en-x-pirate/test.ftl",
        source: "plain = { NOPE() } arr\n{ broken\nlater = { other-message } arr\n",
    };
    let bundles = Bundles::new(&[english, pirate]);
    assert_eq!(bundles.format(pirate_language(), "plain", None), "Plain");
    assert_eq!(bundles.format(pirate_language(), "later", None), "Later");
    assert_eq!(bundles.format(pirate_language(), "brand", None), "brand");
    assert_eq!(bundles.format(EN_US, "brand", None), "brand");
}

fn pirate_language() -> &'static Language {
    find("en-x-pirate").unwrap()
}

#[test]
fn shared_helpers_speak_pirate() {
    let now = ts("2026-09-26T20:00:00Z");
    with_language("en-x-pirate", || {
        assert_eq!(
            shared::relative(now, ts("2026-09-26T19:59:31Z")),
            "29 s gone"
        );
        assert_eq!(
            shared::relative(now, ts("2026-09-24T20:00:00Z")),
            "2 days gone"
        );
        assert_eq!(
            shared::day_label(now, ts("2026-09-26T09:00:00Z"), &TimeZone::UTC),
            "this day"
        );
        assert_eq!(
            shared::day_label(now, ts("2026-09-25T09:00:00Z"), &TimeZone::UTC),
            "day afore"
        );
        assert_eq!(
            shared::day_label(now, ts("2026-09-04T09:00:00Z"), &TimeZone::UTC),
            "Sep 4"
        );
        assert_eq!(shared::size(1536 * 1024), "1.5 MiB");
        assert_eq!(shared::duration_hm(13 * 60), "13 m");
        assert_eq!((shared::yes(), shared::no()), ("aye".into(), "nay".into()));
    });
}

#[test]
fn shared_helpers_speak_shakespearean() {
    let now = ts("2026-09-26T20:00:00Z");
    with_language("en-x-bard", || {
        assert_eq!(
            shared::relative(now, ts("2026-09-24T20:00:00Z")),
            "2 days past"
        );
        assert_eq!(
            shared::day_label(now, ts("2026-09-25T09:00:00Z"), &TimeZone::UTC),
            "yesterday eve"
        );
        assert_eq!(shared::size(1536 * 1024), "1.5 MiB");
        assert_eq!((shared::yes(), shared::no()), ("yea".into(), "nay".into()));
    });
}

#[test]
fn shared_helpers_speak_engwish() {
    let now = ts("2026-09-26T20:00:00Z");
    with_language("en-x-engwish", || {
        assert_eq!(
            shared::day_label(now, ts("2026-09-25T09:00:00Z"), &TimeZone::UTC),
            "yestewday"
        );
        assert_eq!(shared::size(1536 * 1024), "1.5 MiB");
        assert_eq!((shared::yes(), shared::no()), ("yes".into(), "no".into()));
    });
}

#[test]
fn english_uk_puts_the_day_first() {
    let now = ts("2026-12-26T20:00:00Z");
    let day = |date: &str| shared::day_label(now, ts(date), &TimeZone::UTC);
    with_language("en-GB", || {
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        for (month, name) in (1..).zip(months) {
            assert_eq!(
                day(&format!("2026-{month:02}-04T09:00:00Z")),
                format!("4 {name}")
            );
        }
        // The rest is read from American English.
        assert_eq!(day("2026-12-25T09:00:00Z"), "yesterday");
    });
}

#[test]
fn english_uk_ends_a_sentence_as_american_english_does() {
    with_language("en-GB", || {
        for text in ["a", "a?", "a!", "a >w<", "a :3"] {
            assert_eq!(stopped(text), format!("{text}."));
        }
        assert_eq!(stopped("a."), "a.");
    });
}

/// What the check says of English (UK) alone, beside `english`.
fn british_problems(english: &'static str, british: &'static str) -> Vec<String> {
    let catalogs = [
        Catalog {
            tag: "en-US",
            file: "en-US/gui.ftl",
            source: english,
        },
        Catalog {
            tag: "en-GB",
            file: "en-GB/gui.ftl",
            source: british,
        },
    ];
    check::catalogs(&catalogs)
        .into_iter()
        .filter(|problem| problem.starts_with("en-GB"))
        .collect()
}

#[test]
fn a_full_date_has_its_year_and_each_languages_order() {
    let day = jiff::civil::date(2020, 9, 17);
    for (tag, said) in [
        ("en-US", "Sep 17, 2020"),
        ("en-GB", "17 Sep 2020"),
        ("en-x-pirate", "Sep 17, 2020"),
        ("en-x-bard", "Sep 17, 2020"),
        ("en-x-engwish", "Sep 17, 2020"),
    ] {
        with_language(tag, || assert_eq!(shared::date(day), said, "{tag}"));
    }
    with_language("en-x-pseudo", || {
        let said = shared::date(day);
        assert_eq!(said.matches('[').count(), 1, "{said}");
    });
}

#[test]
fn a_day_from_another_year_has_its_year() {
    let now = ts("2026-09-26T20:00:00Z");
    let day = |date: &str| shared::day_label_with_year(now, ts(date), &TimeZone::UTC);
    assert_eq!(day("2026-09-26T09:00:00Z"), "today");
    assert_eq!(day("2026-09-25T09:00:00Z"), "yesterday");
    assert_eq!(day("2026-01-01T00:00:00Z"), "Jan 1");
    assert_eq!(day("2025-12-31T23:59:59Z"), "Dec 31, 2025");
    // Clock skew can put a time after now.
    assert_eq!(day("2027-02-01T09:00:00Z"), "Feb 1, 2027");
    // The year is the one in the zone shown, for the day and for now.
    let east = TimeZone::fixed(jiff::tz::offset(2));
    let east_day = |now: &str, date: &str| shared::day_label_with_year(ts(now), ts(date), &east);
    assert_eq!(
        east_day("2026-09-26T20:00:00Z", "2025-12-31T23:00:00Z"),
        "Jan 1"
    );
    assert_eq!(
        east_day("2026-12-31T23:00:00Z", "2026-09-04T09:00:00Z"),
        "Sep 4, 2026"
    );
    for (tag, said) in [
        ("en-GB", "4 Sep 2024"),
        ("en-x-pirate", "Sep 4, 2024"),
        ("en-x-bard", "Sep 4, 2024"),
        ("en-x-engwish", "Sep 4, 2024"),
    ] {
        with_language(tag, || {
            assert_eq!(day("2024-09-04T09:00:00Z"), said, "{tag}");
        });
    }
    with_language("en-x-pseudo", || {
        let said = day("2024-09-04T09:00:00Z");
        assert!(said.contains("2024"), "{said}");
        assert_eq!(said.matches('[').count(), 1, "{said}");
    });
}

#[test]
fn yesterday_stays_a_word_when_it_was_last_year() {
    let now = ts("2027-01-01T12:00:00Z");
    let day = |date: &str| shared::day_label_with_year(now, ts(date), &TimeZone::UTC);
    assert_eq!(day("2027-01-01T00:00:00Z"), "today");
    assert_eq!(day("2026-12-31T09:00:00Z"), "yesterday");
    assert_eq!(day("2026-12-30T09:00:00Z"), "Dec 30, 2026");
}

#[test]
fn english_uk_may_leave_out_only_what_reads_the_same() {
    let english = "a = Add to favorites\nb = Unfavorite\nc = Colors\nd = Plain\n\
                   e = Behavior\nf = Center\ng = Gray\nh = License\ni = Organize\n\
                   j = Customize\nk = Labeled\nl = Unrecognized\nm = Finalizing\n\
                   n = Flavor\no = Catalog\np = Humor\nq = Canceling\n\
                   r = Unfavorable\ns = Initialize\nt = Minimize\nu = Maximize\n\
                   v = Optimize\nw = Synchronize\nx = Authorized\ny = Reorganize\n\
                   z = Signaled\nz1 = Analyzes\nz2 = Favor\n";
    let missing: Vec<String> = british_problems(english, "");
    let named: Vec<&str> = missing
        .iter()
        .filter_map(|problem| problem.strip_prefix("en-GB: ")?.split(' ').next())
        .collect();
    assert_eq!(
        named,
        [
            "a", "b", "c", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r",
            "s", "t", "u", "v", "w", "x", "y", "z", "z1", "z2"
        ],
        "{missing:#?}"
    );
    assert_eq!(missing[0], "en-GB: a is missing, and en-US has favorites");
}

#[test]
fn english_uk_needs_its_own_date() {
    let without: Vec<Catalog> = SHARED
        .iter()
        .filter(|catalog| catalog.tag != "en-GB")
        .copied()
        .collect();
    assert_eq!(
        check::catalogs(&without),
        [
            "en-GB: day-date is missing, and has to differ",
            "en-GB: day-date-year is missing, and has to differ"
        ]
    );
}

#[test]
fn an_english_uk_message_differs_and_has_no_american_spelling_in_any_form() {
    let english = "a = { $n ->\n    [one] Canceled.\n   *[other] { $n } canceled\n}\n\
                   b = Plain\n";
    assert_eq!(
        british_problems(
            english,
            "a = { $n ->\n    [one] Cancelled.\n   *[other] { $n } canceled\n}\n\
             b = Plain\ngone = Gone\n",
        ),
        [
            "en-GB: gone isn't in en-US",
            "en-GB/gui.ftl: a still has canceled",
            "en-GB/gui.ftl: b is the same as en-US; leave it out",
        ]
    );
}

#[test]
fn one_form_of_an_english_uk_message_may_be_all_that_differs() {
    let english = "a = { $n ->\n    [one] Canceled.\n   *[other] { $n } left\n}\n";
    let british = "a = { $n ->\n    [one] Cancelled.\n   *[other] { $n } left\n}\n";
    assert_eq!(british_problems(english, british), Vec::<String>::new());
}

#[test]
fn only_the_words_people_see_have_to_be_british() {
    // Ids, arguments, and what's typed in backticks, argument and all.
    let typed = "color-a = { $color }\nb = Run `wineo set color`\n\
                 c = Run `wineo { $favorite } color` now\n";
    assert_eq!(british_problems(typed, ""), Vec::<String>::new());
    // Words that only start like an American one.
    let british = "d = A humorous one, licensed for licensing\ne = Catalog\n";
    assert_eq!(
        british_problems(british, "e = Catalogue\n"),
        Vec::<String>::new()
    );
    // What follows the backticks is seen again.
    assert_eq!(
        british_problems("f = Run `wineo` in color\n", ""),
        ["en-GB: f is missing, and en-US has color"]
    );
}

#[test]
fn an_english_uk_copy_that_only_respells_passes() {
    let english = "a = Behavior Canceled canceling cataloged cataloging catalogs centered \
                   centering centers colors customize favorite Unfavorite finalizing flavor gray \
                   humor labeled labeling license organize unrecognized CANCELED\n\
                   b = { $n ->\n    [one] { $n } color\n   *[other] Run `wineo set color` for { $n } colors\n}\n\
                   c = { \" \" }canceled\n\
                   d = The import was cancelled, not the color\n\
                   e = cataloger colorize colorizing colorization unfavorable initializes \
                   minimized maximizing optimizes synchronized authorization reorganized \
                   signaled analyzed analysis\n";
    let british = "a = Behaviour Cancelled cancelling catalogued cataloguing catalogues centred \
                   centring centres colours customise favourite Unfavourite finalising flavour grey \
                   humour labelled labelling licence organise unrecognised CANCELLED\n\
                   b = { $n ->\n    [one] { $n } colour\n   *[other] Run `wineo set color` for { $n } colours\n}\n\
                   c = { \" \" }cancelled\n\
                   d = The import was cancelled, not the colour\n\
                   e = cataloguer colourise colourising colourisation unfavourable initialises \
                   minimised maximising optimises synchronised authorisation reorganised \
                   signalled analysed analysis\n";
    assert_eq!(british_problems(english, british), Vec::<String>::new());
}

#[test]
fn an_english_uk_copy_fails_until_it_follows_its_english() {
    let english = "a = Canceled. Try again.\n\
                   b = { $n ->\n    [one] { $n } game canceled\n   *[other] { $n } games were canceled\n}\n\
                   c = { $n ->\n    [0] Nothing canceled\n   *[other] { $n } canceled\n}\n\
                   d = Run `wineo set color` for color\n\
                   e = canceled\n";
    let british = "a = Cancelled.\n\
                   b = { $n ->\n    [one] { $n } game cancelled\n   *[other] { $n } games cancelled\n}\n\
                   c = { $n ->\n   *[other] { $n } cancelled\n}\n\
                   d = Run `wineo set colour` for colour\n\
                   e = Cancelled\n";
    let stale: Vec<String> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|id| format!("en-GB/gui.ftl: {id} differs from en-US by more than spelling"))
        .collect();
    assert_eq!(british_problems(english, british), stale);
}

#[test]
fn a_name_keeps_its_spelling_in_english_uk() {
    let english = "a = A Game Boy Color game\nb = Game Boy Color colors\n\
                   c = Game Boy Color colors\nd = Game Boy Color colors\n\
                   e = Game Boy Color colors\n";
    let british = "b = Game Boy Color colours\nc = Game Boy Colour colours\n\
                   e = Neo Geo Pocket Color colours\n";
    let mut problems = british_problems(english, british);
    problems.sort();
    assert_eq!(
        problems,
        [
            "en-GB/gui.ftl: c differs from en-US by more than spelling",
            "en-GB/gui.ftl: e differs from en-US by more than spelling",
            "en-GB: d is missing, and en-US has colors",
        ]
    );
}

#[test]
fn an_english_uk_copy_that_respells_too_much_fails() {
    let english = "a = licensed color\nb = licensing color\nc = humorous color\n\
                   d = centering color\ne = coloration color\nf = licensee color\n";
    let british = "a = licenced colour\nb = licencing colour\nc = humourous colour\n\
                   d = centreing colour\ne = colouration colour\nf = licencee colour\n";
    let misspelled: Vec<String> = british_problems(english, british)
        .into_iter()
        .filter(|problem| problem.contains("misspells"))
        .collect();
    assert_eq!(
        misspelled,
        [
            "en-GB/gui.ftl: a misspells licenced",
            "en-GB/gui.ftl: b misspells licencing",
            "en-GB/gui.ftl: c misspells humourous",
            "en-GB/gui.ftl: d misspells centreing",
            "en-GB/gui.ftl: e misspells colouration",
            "en-GB/gui.ftl: f misspells licencee",
        ]
    );
}

#[test]
fn english_uk_needs_no_copy_of_what_british_spells_the_same() {
    let english = "a = licensed\nb = licensee\nc = licensing\nd = coloration\n\
                   e = colorimetry\nf = humorist\ng = humorous\nh = analysis\n";
    assert_eq!(british_problems(english, ""), Vec::<String>::new());
}

#[test]
fn every_shared_catalog_parses_and_matches_english() {
    assert_eq!(check::catalogs(SHARED), Vec::<String>::new());
}

#[test]
fn every_shared_message_is_used_and_every_use_exists() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert_eq!(check::usage(&[&source], SHARED), Vec::<String>::new());
}

fn has(problems: &[String], needle: &str) -> bool {
    problems.iter().any(|problem| problem.contains(needle))
}

#[test]
fn the_catalog_check_finds_each_kind_of_problem() {
    let broken = Catalog {
        tag: "en-US",
        file: "en-US/broken.ftl",
        source: "fine = Fine\nbroken = { $\n",
    };
    let english = Catalog {
        tag: "en-US",
        file: "en-US/gui.ftl",
        source: "a = A { $x }\nb = B\nyes-again = { $n }\nday-today = today\n",
    };
    let pirate = Catalog {
        tag: "en-x-pirate",
        file: "en-x-pirate/gui.ftl",
        source: "a = Arr { $y }\nc = C\nyes-again = { $n ->\n   *[other] { $n }\n}\nfine = Fine\n",
    };
    let pseudo = Catalog {
        tag: "en-x-pseudo",
        file: "en-x-pseudo/gui.ftl",
        source: "",
    };
    let problems = check::catalogs(&[broken, english, pirate, pseudo]);
    assert!(has(&problems, "en-US/broken.ftl: "), "{problems:#?}");
    assert!(
        has(
            &problems,
            "en-x-pirate: a takes {\"y\"}, but en-US's takes {\"x\"}"
        ),
        "{problems:#?}"
    );
    assert!(has(&problems, "en-x-pirate: b is missing"), "{problems:#?}");
    assert!(
        has(&problems, "en-x-pirate: c isn't in en-US"),
        "{problems:#?}"
    );
    assert!(
        has(
            &problems,
            "en-US/gui.ftl: day-today is already in en-US/shared.ftl"
        ),
        "{problems:#?}"
    );
    assert!(
        has(
            &problems,
            "en-x-pseudo/gui.ftl: no shipped language en-x-pseudo"
        ),
        "{problems:#?}"
    );
    // Shakespearean English has no catalog here, so it misses this one.
    assert!(!has(&problems, "en-x-pirate: yes-again"), "{problems:#?}");
}

#[test]
fn a_language_with_no_catalog_misses_every_message() {
    let english = Catalog {
        tag: "en-US",
        file: "en-US/gui.ftl",
        source: "first = First\nsecond = Second { $n }\n",
    };
    assert_eq!(
        check::catalogs(&[english]),
        [
            "en-x-pirate: first is missing",
            "en-x-pirate: second is missing",
            "en-x-bard: first is missing",
            "en-x-bard: second is missing",
            "en-x-engwish: first is missing",
            "en-x-engwish: second is missing"
        ]
    );
}

#[test]
fn the_catalog_check_finds_a_repeat_in_one_file_and_a_message_without_a_value() {
    let english = Catalog {
        tag: "en-US",
        file: "en-US/gui.ftl",
        source: "twice = First { $a }\ntwice = Second { $b }\nlabel =\n    .title = Only an attribute\n",
    };
    let pirate = Catalog {
        tag: "en-x-pirate",
        file: "en-x-pirate/gui.ftl",
        source: "twice = Arr { $a }\nlabel =\n    .title = Only an attribute\n",
    };
    let problems = check::catalogs(&[english, pirate]);
    assert!(
        has(
            &problems,
            "en-US/gui.ftl: twice is already in en-US/gui.ftl"
        ),
        "{problems:#?}"
    );
    assert!(
        has(&problems, "en-US/gui.ftl: label has no value"),
        "{problems:#?}"
    );
    assert!(
        has(&problems, "en-x-pirate/gui.ftl: label has no value"),
        "{problems:#?}"
    );
    // Parity checks the first, which is the one the bundles keep.
    assert!(!has(&problems, "takes"), "{problems:#?}");
}

#[test]
fn the_catalog_check_formats_every_message() {
    let english = Catalog {
        tag: "en-US",
        file: "en-US/gui.ftl",
        source: "brand = { -ship } ahoy\n-ship = Ship\ncount = { $n } { $n ->\n    [one] item\n   *[other] items\n}\n",
    };
    let pirate = Catalog {
        tag: "en-x-pirate",
        file: "en-x-pirate/gui.ftl",
        source: "brand = { -vessel } ahoy\ncount = { NOPE($n) } { gone }\n",
    };
    let problems = check::catalogs(&[english, pirate]);
    assert!(
        has(&problems, "en-x-pirate: brand doesn't format"),
        "{problems:#?}"
    );
    assert!(
        has(&problems, "en-x-pirate: count doesn't format"),
        "{problems:#?}"
    );
    assert!(!has(&problems, "en-US: "), "{problems:#?}");
}

#[test]
fn the_usage_check_reads_only_real_tr_calls() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("nested/tests")).unwrap();
    let source = r###"
fn a() { tr!("used"); } // tr!("trailing")
/* tr!("block") */
fn b() {
    tr!(
        "ghost", n = 1);
}
fn c(id: &str) { tr!(id); }
fn d() { wineo_l10n::tr!["square"]; tr!{"curly"}; tr! ("spaced"); tr!(r"raw"); }
fn e() -> String { format!("{}", tr!("nested")) }
fn f() { let _ = "tr!(\"in-a-string\")"; }
#[cfg(not(test))]
fn g() { tr!("real-only"); }
#[cfg(test)]
fn h() { tr!("test-fn"); }
#[cfg(test)]
mod inline { fn i() { tr!("test-mod"); } }
#[cfg(all(test, unix))]
fn j() { tr!("test-all"); }
"###;
    std::fs::write(root.join("nested/view.rs"), source).unwrap();
    for file in [
        "nested/tests.rs",
        "nested/view_tests.rs",
        "nested/tests/more.rs",
    ] {
        std::fs::write(root.join(file), "fn t() { tr!(\"test-file\"); }").unwrap();
    }
    std::fs::write(root.join("notes.txt"), "tr!(\"ignored\")").unwrap();
    let english = Catalog {
        tag: "en-US",
        file: "en-US/gui.ftl",
        source: "used = U\nsquare = S\ncurly = C\nspaced = P\nraw = R\nnested = N\nreal-only = O\nidle = I\n",
    };
    let missing = root.join("nowhere");
    let problems = check::usage(&[root, &missing], &[english]);
    let view = root.join("nested/view.rs");
    assert_eq!(
        problems,
        [
            format!("{}: doesn't exist", missing.display()),
            format!("{}:5: en-US has no message ghost", view.display()),
            format!("{}:8: tr! needs a literal message id", view.display()),
            "en-US: idle is never used".to_owned(),
        ]
    );
}

#[test]
fn the_usage_check_skips_every_kind_of_test_code() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    std::fs::create_dir_all(src.join("helpers")).unwrap();
    std::fs::create_dir_all(src.join("live")).unwrap();
    std::fs::create_dir_all(src.join("outer")).unwrap();
    std::fs::write(
        src.join("outer/nested_fixture.rs"),
        "fn o() { tr!(\"x-inline-nested\"); }\n",
    )
    .unwrap();
    let lib = r#####"
mod live;
#[cfg(test)]
mod helpers;
#[cfg(test)]
#[path = "odd_name.rs"]
mod oddly;
#[cfg(any(test))]
mod any_test;
mod outer {
    #[cfg(test)]
    mod nested_fixture;
}
#[test]
fn a() { tr!("x-test-attr"); }
#[tokio::test]
async fn b() { tr!("x-tokio-test"); }
trait T {
    #[cfg(test)]
    fn c() { tr!("x-trait-default"); }
    fn d() { tr!("live-trait"); }
}
fn e() {
    #[cfg(test)]
    let _ = tr!("x-let");
    #[cfg(test)]
    tr!("x-stmt-macro");
    #[cfg(test)]
    {
        tr!("x-block");
    }
    match 1 {
        #[cfg(test)]
        0 => drop(tr!("x-arm")),
        _ => drop(tr!("live-fn")),
    }
}
#[cfg(any(test, unix))]
fn f() { tr!("live-any-two"); }
"#####;
    std::fs::write(src.join("lib.rs"), lib).unwrap();
    std::fs::write(
        src.join("live.rs"),
        "mod inner;\n#[cfg(test)]\nmod fixtures;\nfn g() { tr!(\"live-file\"); }\n",
    )
    .unwrap();
    std::fs::write(
        src.join("live/inner.rs"),
        "fn h() { tr!(\"live-nested\"); }\n",
    )
    .unwrap();
    std::fs::write(
        src.join("live/fixtures.rs"),
        "fn i() { tr!(\"x-nested-test-mod\"); }\n",
    )
    .unwrap();
    std::fs::write(
        src.join("helpers.rs"),
        "mod deeper;\nfn j() { tr!(\"x-test-mod-file\"); }\n",
    )
    .unwrap();
    std::fs::write(
        src.join("helpers/deeper.rs"),
        "fn k() { tr!(\"x-under-test-mod\"); }\n",
    )
    .unwrap();
    std::fs::write(
        src.join("odd_name.rs"),
        "fn l() { tr!(\"x-path-attr\"); }\n",
    )
    .unwrap();
    std::fs::write(src.join("any_test.rs"), "fn m() { tr!(\"x-any-test\"); }\n").unwrap();
    std::fs::write(
        src.join("marked.rs"),
        "#![cfg(test)]\nfn n() { tr!(\"x-inner-attr\"); }\n",
    )
    .unwrap();
    let english = Catalog {
        tag: "en-US",
        file: "en-US/gui.ftl",
        source: "live-trait = A\nlive-fn = B\nlive-any-two = C\nlive-file = D\nlive-nested = E\n",
    };
    // Each `x-` id is test code's, so it would be an unknown id if counted.
    assert_eq!(check::usage(&[&src], &[english]), Vec::<String>::new());
}

#[test]
fn the_catalog_check_formats_every_plural_branch() {
    let english = Catalog {
        tag: "en-US",
        file: "en-US/gui.ftl",
        source: "count = { $n ->\n    [one] one\n   *[other] { $n }\n}\nnamed = { $who }\n",
    };
    let pirate = Catalog {
        tag: "en-x-pirate",
        file: "en-x-pirate/gui.ftl",
        source: "count = { $n ->\n    [0] { -gone }\n    [5] { NOPE() }\n   *[other] { $n }\n}\nnamed = { $who ->\n    [word] { -word }\n   *[other] { $who }\n}\n",
    };
    let problems = check::catalogs(&[english, pirate]);
    assert!(
        has(
            &problems,
            "en-x-pirate: count doesn't format: Resolver error: Unknown term: -gone"
        ),
        "{problems:#?}"
    );
    assert!(
        has(
            &problems,
            "en-x-pirate: count doesn't format: Resolver error: Unknown function: NOPE()"
        ),
        "{problems:#?}"
    );
    assert!(
        has(&problems, "en-x-pirate: named doesn't format"),
        "{problems:#?}"
    );
    assert!(!has(&problems, "en-US: "), "{problems:#?}");
}

#[test]
fn the_comparison_scan_finds_text_compared_against_words() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    std::fs::create_dir_all(src.join("flow")).unwrap();
    let source = r#####"
fn a(label: &str) -> bool { label == "Saved" }
fn b(label: &str) -> bool { "Saved" != label }
fn c(label: &str) -> bool { label.starts_with("Saving") || label.ends_with("done") }
fn d(label: &str) -> Option<&str> { label.strip_prefix("Error: ").or(label.strip_suffix(" ok")) }
fn e(label: &str) -> bool { label.contains("retry") }
fn f(label: Option<&str>) -> bool { label == Some("Done") }
fn g(label: &str) -> String { format!("{}", label == "In a macro") }
fn h(label: &str) -> bool { matches!(label, _ if label.contains("guarded")) }
fn i(label: &str) -> bool { label == "x" || label == "1 2" || label.contains('a') }
fn j(label: &str) -> bool { label == name() }
#[cfg(test)]
fn k(label: &str) -> bool { label == "Test only" }
fn l(path: &std::path::Path) -> bool { path.ends_with("listed.exe") }
"#####;
    std::fs::write(src.join("flow/view.rs"), source).unwrap();
    std::fs::write(
        src.join("tests.rs"),
        "fn t(a: &str) -> bool { a == \"Tests\" }",
    )
    .unwrap();
    let allowed = "# a comment\n\nflow/view.rs: ends_with \"listed.exe\": a file name\nflow/view.rs: == \"Gone\": was here once\nflow/view.rs: != \"Why\":\n";
    let problems = check::comparisons(&[&src], allowed);
    let view = src.join("flow/view.rs");
    let at = |line: usize, site: &str| {
        format!(
            "{}:{line}: {site} compares against English; compare a value, or list the site with why",
            view.display()
        )
    };
    assert_eq!(
        problems,
        [
            "allowlist: flow/view.rs: != \"Why\": needs a site and a reason".to_owned(),
            at(2, "== \"Saved\""),
            at(3, "!= \"Saved\""),
            at(4, "starts_with \"Saving\""),
            at(4, "ends_with \"done\""),
            at(5, "strip_prefix \"Error: \""),
            at(5, "strip_suffix \" ok\""),
            at(6, "contains \"retry\""),
            at(7, "== \"Done\""),
            at(8, "== \"In a macro\""),
            at(9, "contains \"guarded\""),
            "allowlist: flow/view.rs: == \"Gone\" isn't in the source any more".to_owned(),
        ]
    );
}

#[test]
fn the_comparison_scan_finds_word_patterns_and_either_sides_method() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    let source = r#####"
fn a(label: &str) -> u8 { match label { "Saved" => 1, "x" | "1" => 2, _ => 3 } }
fn b(label: Option<&str>) -> bool { if let Some("Done") = label { true } else { false } }
fn c(mut label: Option<&str>) { while let Some("More") = label { label = None; } }
fn d(label: Option<&str>) { let Some("Ready") = label else { return }; }
fn e(label: &str) -> bool { matches!(label, "Open" | "Closed") }
fn f(label: &str) -> bool { label.eq("Same") || label.ne("Other") }
fn g(label: &str) -> bool { label.eq_ignore_ascii_case("Case") }
fn h(label: &str) -> bool { "Prefix here".starts_with(label) }
fn i(label: &str) -> bool { label == NAMED }
fn j(label: &str) -> u8 { match label { "listed" => 1, _ => 2 } }
fn k(label: &str) -> bool { ["Yes", "No", "x"].contains(&label) }
fn l(label: &str) -> bool { label.starts_with(["Load", "1"]) || label.ends_with(&["End"]) }
fn m(label: &str) -> Option<&str> { label.strip_prefix(["Pre"]).or(label.strip_suffix(["Post"])) }
fn n(label: &str) -> bool { label.contains(['a', 'b']) || ["Not"].eq(&[label]) }
"#####;
    std::fs::write(src.join("view.rs"), source).unwrap();
    let allowed = "view.rs: match \"listed\": an id, written \"listed\": as the file has it\n";
    let problems = check::comparisons(&[&src], allowed);
    let view = src.join("view.rs");
    let at = |line: usize, site: &str| {
        format!(
            "{}:{line}: {site} compares against English; compare a value, or list the site with why",
            view.display()
        )
    };
    assert_eq!(
        problems,
        [
            at(2, "match \"Saved\""),
            at(3, "match \"Done\""),
            at(4, "match \"More\""),
            at(5, "match \"Ready\""),
            at(6, "match \"Open\""),
            at(6, "match \"Closed\""),
            at(7, "eq \"Same\""),
            at(7, "ne \"Other\""),
            at(8, "eq_ignore_ascii_case \"Case\""),
            at(9, "starts_with \"Prefix here\""),
            at(12, "contains \"Yes\""),
            at(12, "contains \"No\""),
            at(13, "starts_with \"Load\""),
            at(13, "ends_with \"End\""),
            at(14, "strip_prefix \"Pre\""),
            at(14, "strip_suffix \"Post\""),
        ]
    );
}

#[test]
fn views_that_skip_the_noting_wrappers_are_named() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    let source = r#####"
use iced::widget::{column, text_input};
use iced::widget::tooltip::Position;
use iced::widget::pick_list as picker;
fn a() { let _ = iced::widget::tooltip(x, y, Position::Top); }
fn b() { let _ = picker(o, s, f).placeholder("Pick"); }
fn c() { let _ = crate::ui::pick_list(o, s, f).noted_placeholder(p); }
fn d() { let _ = grid.collapse.placeholder(); }
#[cfg(test)]
fn e() { let _ = iced::widget::text_input("a", "b"); }
fn f() { let _ = iced::widget::Tooltip::new(x, y, Position::Top); }
fn g() { let _ = TextInput::new("a", "b"); }
fn h() { let _ = widget::pick_list::PickList::new(o, s, f); }
fn i() { let _ = Tooltip::with_gap(x); }
"#####;
    std::fs::write(src.join("view.rs"), source).unwrap();
    std::fs::write(
        src.join("ui.rs"),
        "pub fn text_input() { iced::widget::text_input(\"a\", \"b\"); }",
    )
    .unwrap();
    let problems = check::direct_widgets(&[&src], "ui.rs");
    let view = src.join("view.rs");
    let at = |line: usize, what: &str| {
        format!(
            "{}:{line}: {what}; use the wrapper in ui.rs, which the pseudo sweep sees",
            view.display()
        )
    };
    assert_eq!(
        problems,
        [
            at(2, "imports iced::widget::text_input"),
            at(4, "imports iced::widget::pick_list"),
            at(5, "calls iced::widget::tooltip"),
            at(6, "a pick list's placeholder set directly"),
            at(11, "calls iced::widget::Tooltip::new"),
            at(12, "calls TextInput::new"),
            at(13, "calls widget::pick_list::PickList::new"),
        ]
    );
}

#[test]
fn core_leaves_out_the_languages_the_table_says() {
    let english = Catalog {
        tag: "en-US",
        file: "en-US/core.ftl",
        source: "core-a = A\n",
    };
    // Engwish words core, so it needs each message.
    assert_eq!(
        check::core_catalogs(&[english]),
        ["en-x-engwish: core-a is missing"]
    );
    let engwish = Catalog {
        tag: "en-x-engwish",
        file: "en-x-engwish/core.ftl",
        source: "core-a = Aww\n",
    };
    assert_eq!(
        check::core_catalogs(&[english, engwish]),
        Vec::<String>::new()
    );
    let pirate = Catalog {
        tag: "en-x-pirate",
        file: "en-x-pirate/core.ftl",
        source: "core-a = Arr\n",
    };
    let problems = check::core_catalogs(&[english, engwish, pirate]);
    assert!(
        has(
            &problems,
            "en-x-pirate/core.ftl: en-x-pirate leaves core's messages out"
        ),
        "{problems:#?}"
    );
    let leaves: Vec<_> = LANGUAGES
        .iter()
        .filter(|language| !language.core)
        .map(|language| language.tag)
        .collect();
    assert_eq!(leaves, ["en-x-pirate", "en-x-bard"]);
}

#[test]
fn the_text_check_holds_calls_to_their_messages() {
    let dir = tempfile::tempdir().unwrap();
    let source = r##"
macro_rules! fail { ($($t:tt)+) => { return Err($crate::text!($($t)+).into()) }; }
fn a() { text!("core-plain"); }
fn b() { fail!("core-args", path, error = Message::of(&a, "x"),); }
fn c() { text!("core-args", path); }
fn d() { format!("{}", text!("core-inner", list = vec![text!("core-gone")])); }
fn e(id: &str) { text!(id); }
fn f() { text!("core-plain", extra = 1); }
fn g() { text!("plain-name"); }
#[cfg(test)]
fn h() { text!("core-test"); }
fn i() { text!("core-args", path = 1, error, path = 2); }
macro_rules! named { ($id:literal, $a:expr) => { text!($id, path = $a, error = 1) }; }
macro_rules! passed { ($a:expr) => { text!("core-args", path = $a, error = 1) }; }
fn j() { text!("core-files", n = "2", count = count(2)); }
fn k() { text!("core-files", n = count(2), count = files.len()); }
fn l(count: Count) { text!("core-files", n = "2", count); }
"##;
    std::fs::write(dir.path().join("a.rs"), source).unwrap();
    let english = Catalog {
        tag: "en-US",
        file: "en-US/core.ftl",
        source: "core-plain = P\ncore-args = { $path } { $error }\ncore-inner = { $list }\ncore-idle = I\nplain-name = N\ncore-files = { $n } { $count ->\n    [one] file\n   *[other] files\n}\n",
    };
    let file = dir.path().join("a.rs");
    let file = file.display();
    let mut problems = check::texts(&[dir.path()], &[english]);
    problems.sort();
    let mut expected = [
        format!("{file}:5: core-args takes {{\"error\", \"path\"}}, but is given {{\"path\"}}"),
        format!("{file}:6: en-US has no message core-gone"),
        format!("{file}:7: needs a literal message id"),
        format!("{file}:8: core-plain takes {{}}, but is given {{\"extra\"}}"),
        format!("{file}:12: core-args is given path twice"),
        format!("{file}:13: needs a literal message id"),
        format!("{file}:16: core-files picks a plural form by count, so it takes count(..)"),
        format!("{file}:16: core-files picks no plural form by n, so it takes no count(..)"),
        format!("{file}:17: core-files picks a plural form by count, so it takes count(..)"),
        "en-US: core-idle is never used".to_owned(),
        "en-US: plain-name doesn't start with core-".to_owned(),
    ];
    expected.sort();
    assert_eq!(problems, expected);
}

/// Whether each language's own select is one of plurals.
#[test]
fn a_plural_argument_is_never_shown() {
    let both = |source| {
        [
            ("en-US", "en-US/core.ftl"),
            ("en-x-engwish", "en-x-engwish/core.ftl"),
        ]
        .map(|(tag, file)| Catalog { tag, file, source })
    };
    let says = |source| check::core_catalogs(&both(source));
    let shows = ["en-US: core-a shows $count, which only picks a plural form"];
    for source in [
        "core-a = { $count ->\n    [one] a file\n   *[other] { $count } files\n}\n",
        "core-a = { $count }: { $count ->\n    [0] none\n   *[other] some\n}\n",
        "core-a = { $count ->\n   *[other] { NUMBER($count) }\n}\n",
        "core-a = { $x ->\n    [a] { $count ->\n        [one] b\n       *[other] c\n    }\n   *[b] { $count }\n}\n",
    ] {
        assert!(
            has(&says(source), shows[0]),
            "{source}: {:#?}",
            says(source)
        );
    }
    for source in [
        // Words, though one of them is `other`.
        "core-a = { $kind ->\n    [config] a\n   *[other] { $kind }\n}\n",
        "core-a = { $n } { $count ->\n    [one] file\n   *[other] files\n}\n",
    ] {
        assert_eq!(says(source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn no_id_is_in_two_crates() {
    let catalog = |source| {
        [Catalog {
            tag: "en-US",
            file: "en-US/x.ftl",
            source,
        }]
    };
    let (one, two) = (catalog("a = A\nb = B\n"), catalog("c = C\nb = B\n"));
    assert_eq!(
        check::distinct(&[&one, &two]),
        ["en-US: b is in two crates' catalogs"]
    );
    assert_eq!(check::distinct(&[&one, SHARED]), Vec::<String>::new());
}

#[test]
fn error_types_are_found_however_they_are_made() {
    let dir = tempfile::tempdir().unwrap();
    let source = r#"
#[derive(Debug, thiserror::Error)]
enum Derived {}
#[derive(Debug, Error)]
struct Short;
#[derive(Debug)]
struct Plain;
struct Written;
impl std::error::Error for Written {}
mod inner { struct Deep; impl StdError for Deep {} }
impl From<Error> for Plain {}
#[cfg(test)]
mod tests { #[derive(Error)] struct Test; }
"#;
    std::fs::write(dir.path().join("a.rs"), source).unwrap();
    std::fs::create_dir(dir.path().join("a")).unwrap();
    for file in ["lib.rs", "a/b.rs", "a/mod.rs"] {
        std::fs::write(dir.path().join(file), "#[derive(Error)] enum Short {}").unwrap();
    }
    let mut found = check::error_types(dir.path());
    found.sort();
    assert_eq!(
        found,
        [
            "Short",
            "a::Derived",
            "a::Short",
            "a::Short",
            "a::Written",
            "a::b::Short",
            "a::inner::Deep"
        ]
    );
}

#[test]
fn an_error_made_into_a_plain_string_is_named() {
    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    let source = r#####"
fn a(error: E) { let _ = error.to_string(); }
fn b(error: E) { let _ = tr!("id", error = error.to_string()); }
fn c(error: E) { eprintln!("{error}"); }
fn d(failed: E) { bail!("no: {failed:#}"); }
fn e(event: E) { println!("{}: {}", event.name, event.warning); }
fn f(plan: P) { let _ = plan.pin_note().clone().to_string(); }
fn g() { let _ = GalaxyError::Unfinished { name: x }.to_string(); }
fn h(error: E) { let _ = wineo_core::error::chain(&error); }
fn i(notes: V) { let _ = notes.iter().map(ToString::to_string); }
fn j(last_error: E) { let _ = column![text(format!("{why}", why = last_error))]; }
fn k(error: E) { let _ = tr!("id", inner = tr!("id", error = format!("{error:#}"))); }
fn l(error: E) { let _ = match error { error => &error }.kind.to_string(); }
use wineo_core::error::{one_line, Error};
fn m(error: E) { let _ = tr!("id", error = "{error}"); }
fn n(size: u64, error: E) { let _ = (size.to_string(), format!("{size} {error:?} {{error}}")); }
fn o(x: X) { let _ = serde_json::to_string(&x); }
#[cfg(test)]
fn p(error: E) { let _ = error.to_string(); }
fn q(reason: R) { let _ = reason.to_string(); }
fn r(done: D) { let _ = format!("{0} {name}", done.reason, name = done.name); }
fn s(err: E) -> R { err.to_string(); (*failure()?.reason?).to_string() }
"#####;
    std::fs::write(src.join("view.rs"), source).unwrap();
    let allowed = "# a comment\n\nview.rs: `reason.to_string()`: for `--json`\nview.rs: `gone.to_string()`: was here once\nview.rs: `{error}`:\n";
    let view = src.join("view.rs");
    let at = |line: usize, code: &str| {
        format!(
            "{}:{line}: `{code}` makes English of an error; word it with the crate's `language`, or list the site with why",
            view.display()
        )
    };
    assert_eq!(
        check::flattened(&[&src], allowed),
        [
            "allowlist: view.rs: `{error}`: needs a site and a reason".to_owned(),
            at(2, "error.to_string()"),
            at(3, "error.to_string()"),
            at(4, "{error}"),
            at(5, "{failed:#}"),
            at(6, "{event.warning}"),
            at(7, "plan.pin_note().clone().to_string()"),
            at(8, "GalaxyError::Unfinished{name:x}.to_string()"),
            at(9, "wineo_core::error::chain"),
            at(10, "ToString::to_string"),
            at(11, "{last_error}"),
            at(12, "{error:#}"),
            at(14, "error::one_line"),
            at(21, "{done.reason}"),
            at(22, "err.to_string()"),
            at(22, "(*failure()?.reason?).to_string()"),
            "allowlist: view.rs: `gone.to_string()` isn't in the source any more".to_owned(),
        ]
    );
}

#[test]
fn a_sentence_gets_a_full_stop_unless_its_language_ended_it() {
    // English counts only a full stop, as it always has.
    for text in ["a", "a?", "a!", "a >w<", "a :3"] {
        assert_eq!(stopped(text), format!("{text}."));
    }
    assert_eq!(stopped("a."), "a.");
    with_language("en-x-pseudo", || {
        for text in ["a.", "a?", "a!", "a >w<", "a :3", "a! UwU", "uwu"] {
            assert_eq!(stopped(text), text);
        }
        // Not a face of its own, but the end of a path or a name.
        for text in ["a", "/b:3", "suwu", "a >w< b", ""] {
            assert_eq!(stopped(text), format!("{text}."));
        }
    });
}

#[test]
fn an_error_in_an_unusual_place_is_found_too() {
    let root = tempfile::tempdir().unwrap();
    let cases = [
        // Macros with syntax of their own.
        (
            r#"json!({ "error": e.to_string(), "n": 1 })"#,
            "e.to_string()",
        ),
        (
            r#"json!([{ "a": { "b": err.to_string() } }])"#,
            "err.to_string()",
        ),
        ("vec![error.to_string(); 2]", "error.to_string()"),
        ("vec![0; error.to_string().len()]", "error.to_string()"),
        // Values with an error in them.
        ("warnings[0].to_string()", "warnings[0].to_string()"),
        (
            "report.errors()[n].to_string()",
            "report.errors()[n].to_string()",
        ),
        ("format!(\"{}\", errors[0])", "{errors[0]}"),
        (
            "(if a { b } else { error }).to_string()",
            "(if a{ b} else{ error}).to_string()",
        ),
        (
            "(if a { why } else { b }).to_string()",
            "(if a{ why} else{ b}).to_string()",
        ),
        (
            "(match a { _ => error }).to_string()",
            "(match a{ _ => error}).to_string()",
        ),
        ("{ a(); error }.to_string()", "{ a(); error}.to_string()"),
        // Functions named for what they give.
        (
            "key_message(name).to_string()",
            "key_message(name).to_string()",
        ),
        (
            "bail!(\"{}\", text::key_message(name))",
            "{text::key_message(name)}",
        ),
        (
            "errors.iter().map(Display::to_string)",
            "Display::to_string",
        ),
        // Names an error goes by.
        ("format!(\"{msg}\")", "{msg}"),
        ("detail.to_string()", "detail.to_string()"),
        ("format!(\"{}\", check.issue)", "{check.issue}"),
        ("list.map(|m| m.to_string())", "m.to_string()"),
        ("list.map(|s| s.to_string())", "s.to_string()"),
    ];
    for (source, code) in cases {
        std::fs::write(root.path().join("a.rs"), format!("fn a() {{ {source}; }}")).unwrap();
        let problems = check::flattened(&[root.path()], "");
        assert_eq!(problems.len(), 1, "{source}: {problems:?}");
        let squeezed = |text: &str| text.replace(' ', "");
        assert!(
            squeezed(&problems[0]).contains(&squeezed(&format!(":1: `{code}` makes"))),
            "{source}: {problems:?}"
        );
    }
    for source in [
        r#"json!({ "size": size.to_string(), "a": b::c(d) })"#,
        "names[0].to_string()",
        "(if error { a } else { b }).to_string()",
        "{ error; }.to_string()",
        "size_of(name).to_string()",
        "line.to_string()",
    ] {
        std::fs::write(root.path().join("a.rs"), format!("fn a() {{ {source}; }}")).unwrap();
        assert_eq!(
            check::flattened(&[root.path()], ""),
            Vec::<String>::new(),
            "{source}"
        );
    }
}

/// A listed expression says how often it's there, so a copy of it isn't let
/// through with the first.
#[test]
fn a_new_copy_of_a_listed_error_is_named() {
    let root = tempfile::tempdir().unwrap();
    let write = |times: usize| {
        let source = "fn a() { error.to_string(); }\n".repeat(times);
        std::fs::write(root.path().join("a.rs"), source).unwrap();
    };
    let check = |allowed: &str| check::flattened(&[root.path()], allowed);
    let once = "a.rs: `error.to_string()`: for `--json`: a value";
    let twice = "a.rs: `error.to_string()` x2: for `--json`";
    write(1);
    assert_eq!(check(once), Vec::<String>::new());
    assert_eq!(
        check(twice),
        [
            "allowlist: a.rs: `error.to_string()` is listed for 2 and the source has 1; look at each one"
        ]
    );
    write(2);
    assert_eq!(check(twice), Vec::<String>::new());
    assert_eq!(
        check(once),
        [
            "allowlist: a.rs: `error.to_string()` is listed for 1 and the source has 2; look at each one"
        ]
    );
    for bad in [
        "a.rs: `error.to_string()` x1: why",
        "a.rs: `error.to_string()` 2: why",
        "a.rs: `error.to_string()` x2:",
    ] {
        let problems = check(bad);
        assert!(
            problems.contains(&format!("allowlist: {bad} needs a site and a reason")),
            "{problems:?}"
        );
    }
}

/// The problems `check::plain_english` has with a file of `source`, without
/// the parts every one shares.
fn plain_english(source: &str, allowed: &str) -> Vec<String> {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("a.rs");
    std::fs::write(&file, source).unwrap();
    let place = format!("{}:", file.display());
    check::plain_english(&[root.path()], allowed)
        .into_iter()
        .map(|problem| {
            problem.replace(&place, "").replace(
                " is English no other language can word; use text!, or list the site with why",
                "",
            )
        })
        .collect()
}

#[test]
fn an_error_or_value_made_from_english_is_named() {
    for (code, site) in [
        // Each form.
        (r#"bail!("no {name}")"#, r#"bail! "no {name}""#),
        (r#"anyhow::bail!("no way")"#, r#"bail! "no way""#),
        (r#"anyhow!("no way")"#, r#"anyhow! "no way""#),
        (r#"ensure!(a < b, "no way")"#, r#"ensure! "no way""#),
        ("ensure!(a < b)", r#"ensure! "Condition failed""#),
        (r#"a.context("no way")"#, r#"context "no way""#),
        (r#"a.context(|| "no way")"#, r#"context "no way""#),
        (
            r#"a.with_context(|| format!("no {a}"))"#,
            r#"with_context "no {a}""#,
        ),
        (r#"Err("no way")"#, r#"Err "no way""#),
        (r#"Err(format!("no {a}").into())"#, r#"Err "no {a}""#),
        (r#"a.map_err(|_| "no way")"#, r#"map_err "no way""#),
        (r#"a.ok_or("no way")"#, r#"ok_or "no way""#),
        (
            r#"a.ok_or_else(|| "no way".to_owned())"#,
            r#"ok_or_else "no way""#,
        ),
        (r#"io::Error::other("no way")"#, r#"Error::other "no way""#),
        (
            r#"std::io::Error::new(ErrorKind::Other, "no way")"#,
            r#"Error::new "no way""#,
        ),
        (r#"IoError::other("no way")"#, r#"IoError::other "no way""#),
        (r#"anyhow::Error::msg("no way")"#, r#"Error::msg "no way""#),
        (
            r#"serde::de::Error::custom("no way")"#,
            r#"Error::custom "no way""#,
        ),
        (r#"E::custom("no way")"#, r#"E::custom "no way""#),
        (r#"Text::plain("no way")"#, r#"Text::plain "no way""#),
        (
            r#"crate::text::Text::plain(format!("no {a}"))"#,
            r#"Text::plain "no {a}""#,
        ),
        // Strings that take a step to find.
        (
            r#"Text::plain(String::from("no way"))"#,
            r#"Text::plain "no way""#,
        ),
        ("Text::plain(NO_WAY)", r#"Text::plain "NO_WAY""#),
        ("Text::plain(Self::NO_WAY)", r#"Text::plain "NO_WAY""#),
        (
            r#"Text::plain(if a { b } else { "no way" })"#,
            r#"Text::plain "no way""#,
        ),
        (
            r#"Text::plain(match a { _ => { b(); "no way" } })"#,
            r#"Text::plain "no way""#,
        ),
        (
            r#"Text::plain(a.unwrap_or("no way"))"#,
            r#"Text::plain "no way""#,
        ),
        (
            r#"Text::plain("no way".to_owned() + a)"#,
            r#"Text::plain "no way""#,
        ),
        (r#"bail!("{}", "no way")"#, r#"bail! "no way""#),
        (r#"bail!("{a}", a = "no way")"#, r#"bail! "no way""#),
        (r#"bail!("{{no way}}")"#, r#"bail! "{{no way}}""#),
        // The less usual ways to write a form.
        (r#"plain("no way")"#, r#"plain "no way""#),
        (
            r#"anyhow::format_err!("no way")"#,
            r#"format_err! "no way""#,
        ),
        (r#"Err::<(), _>("no way")"#, r#"Err "no way""#),
        (r#"Result::Err("no way")"#, r#"Err "no way""#),
        (
            r#"<io::Error>::other("no way")"#,
            r#"Error::other "no way""#,
        ),
        (r#"<Text>::plain("no way")"#, r#"Text::plain "no way""#),
        (r#"D::Error::custom("no way")"#, r#"Error::custom "no way""#),
        // In a variant or a struct, a format's braces, or what's put in.
        (r#"Err(Error::Bad("no way".into()))"#, r#"Err "no way""#),
        (
            r#"a.map_err(|b| Error::Bad { b, why: "no way" })"#,
            r#"map_err "no way""#,
        ),
        (r#"bail!("{NO_WAY}")"#, r#"bail! "NO_WAY""#),
        (r#"bail!("{a}: {NO_WAY:?}")"#, r#"bail! "NO_WAY""#),
        (
            r#"Text::plain(a.replace("{}", "no way"))"#,
            r#"Text::plain "no way""#,
        ),
        // Inside another macro, and a raw string.
        (r#"vec![Text::plain("no way")]"#, r#"Text::plain "no way""#),
        (r##"bail!(r#"no "way""#)"##, r#"bail! "no \"way\"""#),
        // One over several lines, and one with a comment in it.
        (
            "io::Error::other(\n// why\nformat!(\n\"no \\\n    {a}\"\n))",
            r#"Error::other "no {a}""#,
        ),
        (
            "bail /* text!( */ !( /* \"fine\" */ \"no way\")",
            r#"bail! "no way""#,
        ),
    ] {
        let source = format!("fn a() {{ {code}; }}");
        let line = 1 + source[..source.find("no ").or(source.find("NO_")).unwrap_or(0)]
            .matches('\n')
            .count();
        assert_eq!(
            plain_english(&source, ""),
            [format!("{line}: {site}")],
            "{code}"
        );
    }
}

#[test]
fn the_words_of_a_derived_error_are_named() {
    let source = r#"
#[derive(Error)]
enum A {
    #[error("no way: {0}")]
    B(C),
    #[error("{0}")]
    D(C),
    #[error("no {}", .0.name)]
    E(C),
    #[error(transparent)]
    F(C),
    #[error("{}: {}", .0, "no way")]
    H(C),
    #[cfg(test)]
    #[error("no way")]
    I,
}
#[derive(Error)]
#[error(
    "no {name}"
)]
struct G { name: String }
"#;
    assert_eq!(
        plain_english(source, ""),
        [
            r#"4: #[error] "no way: {0}""#,
            r#"8: #[error] "no {}""#,
            r#"12: #[error] "no way""#,
            r#"20: #[error] "no {name}""#,
        ]
    );
}

#[test]
fn what_only_looks_like_english_made_into_an_error_is_not_named() {
    for code in [
        // A comment, and a string's own text.
        r#"// bail!("no way")"#,
        r#"/* bail!("no way") /* Text::plain("no way") */ */"#,
        r#"/// `Text::plain("no way")`
fn b() {}"#,
        r###"let a = "bail!(\"no way\")";"###,
        r###"let a = r#"Err("no way"); Text::plain("no way")"#;"###,
        // No words of its own.
        r#"bail!("{a}: {b:?}");"#,
        r#"Text::plain(format!("{a}..."));"#,
        r#"Text::plain("");"#,
        r#"bail!("{too_many_words}");"#,
        r#"Text::plain(format!("{a} h"));"#,
        // Core's sentences, and a value from elsewhere.
        r#"bail!(text!("core-no-way"));"#,
        r#"a.context(|| text!("core-no-way", b = "no way"));"#,
        r#"Err(text!("core-no-way", b = "no way"));"#,
        "Text::plain(error.to_string());",
        r#"Text::plain(b("no way"));"#,
        r#"Text::plain(a.strip_prefix("no way"));"#,
        "io::Error::other(error);",
        "a.map_err(io::Error::other);",
        "Err(Errno::INVAL);",
        "a.ok_or(Errno::INVAL);",
        // Neither an error nor a value that's shown.
        r#"a.push("no way");"#,
        r#"a.expect("no way");"#,
        r#"panic!("no way");"#,
        r#"Catalog::new("no way");"#,
        r#"ensure(a, "no way");"#,
        r#"Html::plain("no way");"#,
        r#"<Html>::plain("no way");"#,
        r#"Policy::custom("no way");"#,
        r#"Text::plain(a.replace("no way", "-"));"#,
        r#"bail!("{0} {10:>20}");"#,
        // Only tests have these.
        r#"#[cfg(test)] bail!("no way");"#,
        r#"#[cfg(test)] fn b() { bail!("no way"); }"#,
        r#"#[cfg(test)] mod b { fn c() { Text::plain("no way"); } }"#,
        r#"#[cfg(test)] #[derive(Error)] #[error("no way")] struct B;"#,
    ] {
        let source = format!("fn a() {{\n{code}\n}}");
        assert_eq!(plain_english(&source, ""), Vec::<String>::new(), "{code}");
    }
}

#[test]
fn listed_english_needs_a_reason_and_goes_when_its_site_does() {
    let twice = "fn a() { bail!(\"no \\\"way\\\"\"); }\nfn b() { bail!(\"no \\\"way\\\"\"); }\n";
    let site = r#"a.rs: bail! "no \"way\"""#;
    let check = |allowed: String| plain_english(twice, &allowed);
    assert_eq!(
        check(format!("# why\n\n{site} x2: it's: \"fine\"\n")),
        Vec::<String>::new()
    );
    assert_eq!(
        check(format!("{site}: fine")),
        [format!(
            "allowlist: {site} is listed for 1 and the source has 2; look at each one"
        )]
    );
    assert_eq!(
        check(format!("{site} x2: fine\n{site}: fine")),
        [format!("allowlist: {site} is listed twice")]
    );
    // Another file, form, or wording isn't covered.
    for other in [
        r#"b.rs: bail! "no \"way\"""#,
        r#"a.rs: anyhow! "no \"way\"""#,
        r#"a.rs: bail! "no way""#,
    ] {
        assert_eq!(
            check(format!("{other}: fine")),
            [
                r#"1: bail! "no \"way\"""#.to_owned(),
                r#"2: bail! "no \"way\"""#.to_owned(),
                format!("allowlist: {other} isn't in the source any more"),
            ]
        );
    }
    for bad in [
        site.to_owned(),
        format!("{site}: "),
        format!("{site} x2"),
        format!("{site} x1: fine"),
        "a.rs: bail!: fine".to_owned(),
    ] {
        let bad = bad.trim();
        let problems = check(bad.to_owned());
        assert_eq!(
            problems[0],
            format!("allowlist: {bad} needs a site and a reason")
        );
        assert_eq!(problems.len(), 3, "{problems:?}");
    }
}

#[test]
fn a_message_made_outside_its_macros_is_named() {
    let root = tempfile::tempdir().unwrap();
    let source = r#"
macro_rules! text { ($id:literal) => { $crate::text::Text::new($id, Vec::new()) }; }
fn a() { let _ = text!("core-plain"); }
fn b() { let _ = Text::new("core-plain", Vec::new()); }
fn c() { let _ = vec![crate::text::Text::new("core-plain", Vec::new())]; }
fn d() { let _ = ids.map(Text::new); }
fn e() { let _ = Text::plain("fine"); }
#[cfg(test)]
fn f() { let _ = Text::new("core-plain", Vec::new()); }
"#;
    let file = root.path().join("lib.rs");
    std::fs::write(&file, source).unwrap();
    let at = |line: usize| {
        format!(
            "{}:{line}: calls Text::new; use text!, which the checks read",
            file.display()
        )
    };
    assert_eq!(check::untold_texts(&[root.path()]), [at(4), at(5), at(6)]);
}

/// The most messages, in a thousand, Engwish may leave as en-US has them.
/// Nearly all of them here are units and dates.
const MOST_SAME_ENGWISH: usize = 950;

#[test]
fn engwish_reads_differently_unless_the_message_is_listed() {
    let listed = include_str!("tests/same_as_english_engwish.txt");
    let problems = check::same_as_english(SHARED, "en-x-engwish", listed, MOST_SAME_ENGWISH);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn no_message_about_a_loss_has_a_face_and_every_face_ends_a_sentence() {
    assert_eq!(check::faces(SHARED, ""), Vec::<String>::new());
}

fn beside(english: &'static str, engwish: &'static str) -> [Catalog; 2] {
    [
        ("en-US", "en-US/x.ftl", english),
        ("en-x-engwish", "en-x-engwish/x.ftl", engwish),
    ]
    .map(|(tag, file, source)| Catalog { tag, file, source })
}

#[test]
fn a_message_left_in_english_is_listed_and_a_listed_one_is_in_english() {
    let catalogs = beside(
        "a = Same\nb = Red\nc = { $x }: { \", \" }\nd = { $n ->\n    [one] A dog\n   *[other] Dogs\n}\n",
        "a = Same\nb = Wed\nc = { $x }: { \", \" }\nd = { $n ->\n    [one] A dog\n   *[other] Dogs\n}\n",
    );
    let check = |listed, most| check::same_as_english(&catalogs, "en-x-engwish", listed, most);
    let same = |id| format!("en-x-engwish: {id} is the same as en-US; translate it, or list it");
    let stale = |id| format!("{id} is listed, but it's translated, gone, or has no words");
    assert_eq!(check("", 1000), [same("a"), same("d")]);
    assert_eq!(check("# why\n\na\n d \n", 667), Vec::<String>::new());
    assert_eq!(check("a\na\nd", 1000), ["a is listed twice"]);
    assert_eq!(
        check("a\nb\nc\nd\ngone", 1000),
        [stale("b"), stale("c"), stale("gone")]
    );
    assert_eq!(
        check("a\nd", 666),
        ["2 of 3 messages are the same as en-US, over 666 in a thousand"]
    );
}

#[test]
fn a_case_left_in_english_is_listed_too() {
    let catalogs = beside(
        "a = Pick { $kind ->\n    [icon] icon\n    [grid] grid\n   *[none] { $n }\n}\nb = { $kind ->\n   *[icon] { $n ->\n        [one] an icon\n       *[other] all icons\n    }\n}\n",
        "a = Choose { $kind ->\n    [icon] icon\n    [grid] gwid\n   *[none] { $n }\n}\nb = { $kind ->\n   *[icon] { $n ->\n        [one] one icon\n       *[other] all icons\n    }\n}\n",
    );
    let check = |listed| check::same_as_english(&catalogs, "en-x-engwish", listed, 0);
    let same = |id| format!("en-x-engwish: {id} is the same as en-US; translate it, or list it");
    assert_eq!(
        check(""),
        [same("a[kind=icon]"), same("b[kind=icon][n=other]")]
    );
    assert_eq!(
        check("a[kind=icon]\nb[kind=icon][n=other]"),
        Vec::<String>::new()
    );
    assert_eq!(
        check("a[kind=grid]\na[kind=icon]\nb[kind=icon][n=other]"),
        ["a[kind=grid] is listed, but it's translated, gone, or has no words"]
    );
}

#[test]
fn a_face_on_a_message_about_a_loss_or_a_secret_is_named() {
    let message = |text: &str| -> &'static str { format!("a = {text}\n").leak() };
    let problems = |english, engwish| check::faces(&beside(message(english), message(engwish)), "");
    let named = |found: &[String]| has(found, "about losing something or a secret");
    for english in [
        "Deleting it",
        "Erased",
        "Overwritten",
        "Gone forever.",
        "Permanently",
        "This can't be undone.",
        "The save is LOST",
        "You lose it",
        "losing it",
        "Discarded",
        "Wiping it",
        "Your password",
        "a token: x",
        "the secret's safe",
        "{ $n ->\n    [one] A thing\n   *[other] Lost things\n}",
        "{ \"Lost\" }",
        "Abandon it",
        "Restore it?",
        "Clear it",
        "It's corrupted",
        "Damaged",
        "Destroys it",
        "Dropped",
        "Forget it",
        "Forgot it",
        "The Keychain",
        "Your keyring",
        "Killed",
        "Overwrote it",
        "Pruning",
        "Recovered",
        "Removed",
        "Replaces it",
        "Reset it",
        "Revert it",
        "The rollback",
        "The trash",
        "Undo",
        "Uninstalled",
        "Unregistered",
        "Unsaved changes",
        "Moved aside",
        "It's gone",
        "An API key",
        "Two keys",
        "Kept as plain\n    text",
        "Roll back",
        "Rolled back",
        "Rolling back",
    ] {
        let found = problems(english, "Oh >w<");
        assert!(named(&found), "{english}: {found:?}");
    }
    for engwish in [
        "Oh :3, no",
        "UwU oh",
        "Oh :D now",
        "{ $n ->\n    [one] Oh ;w;.\n   *[other] Oh\n}",
        "Oh noes, it's gone",
        "Oh\n    noes",
        "Yay!",
        "Do it, pwease.",
        "It's gone, sowwy.",
        "Done (nothing went :3)",
        "Oopsie",
        "A smol one",
        "A teeny one",
    ] {
        let found = problems("Deleting it", engwish);
        assert!(named(&found), "{engwish}: {found:?}");
    }
    for (english, engwish) in [
        ("Deleted", "Deweted :"),
        ("Saved", "Saved >w<"),
        // A variable's name isn't words, and neither is part of one.
        ("{ $token } is set", "{ $token } is set :3"),
        ("The closet", "The cwoset uwu"),
        // Only a grave one can't be light.
        ("Saved", "Yay, saved, pwease"),
        // Part of a word isn't one.
        ("Deleted", "Deweted yayness"),
    ] {
        assert_eq!(
            problems(english, engwish),
            Vec::<String>::new(),
            "{engwish}"
        );
    }
}

#[test]
fn a_message_that_may_be_light_is_listed_with_why_while_it_is() {
    let catalogs = beside(
        "a = The trash is empty\nb = Deleted\nc = Trash\n",
        "a = The twash is empty :3\nb = Yay, deweted\nc = Twash\n",
    );
    let check = |fine| check::faces(&catalogs, fine);
    let light = |id, what| {
        format!("en-x-engwish/x.ftl: {id} has {what}, but it's about losing something or a secret")
    };
    let stale = |id| format!("{id} is listed, but it doesn't need to be");
    assert_eq!(check(""), [light("a", ":3"), light("b", "yay")]);
    assert_eq!(
        check("# why\n\na: nothing's in it\n b: fine \n"),
        Vec::<String>::new()
    );
    assert_eq!(check("a: x\nb: x\nc: x\nd: x"), [stale("c"), stale("d")]);
    assert_eq!(
        check("a: x\na: y\nb"),
        [
            "a is listed twice".to_owned(),
            "b needs an id and a reason".to_owned(),
            light("b", "yay")
        ]
    );
}

#[test]
fn a_translation_has_every_case_its_english_has() {
    const ENGLISH: &str = "a = { $kind ->\n    [wine] Wine\n   *[other] Other { $n ->\n        [one] thing\n       *[other] things\n    }\n}\n";
    let check = |engwish| {
        let mut problems = check::core_catalogs(&beside(ENGLISH, engwish));
        problems.retain(|problem| problem.contains("picks its words"));
        problems
    };
    let kinds = |cases| {
        format!(
            "en-x-engwish: a picks its words by {cases}, but en-US's by {{(\"kind\", {{\"other\", \"wine\"}})}}"
        )
    };
    for engwish in [
        ENGLISH,
        // Other plurals, another order, and another default.
        "a = { $kind ->\n    [other] Othew { $n ->\n        [0] nothing\n        [few] some\n       *[other] things\n    }\n   *[wine] Wine\n}\n",
        // The choice picked inside the plural.
        "a = { $n ->\n    [one] { $kind ->\n        [wine] Wine\n       *[other] Othew\n    }\n   *[other] { $kind ->\n        [wine] Wine\n       *[other] Othews\n    }\n}\n",
    ] {
        assert_eq!(check(engwish), Vec::<String>::new(), "{engwish}");
    }
    for (engwish, cases) in [
        (
            "a = { $kind ->\n    [whine] Wine\n   *[other] { $n }\n}\n",
            r#"{("kind", {"other", "whine"})}"#,
        ),
        (
            "a = { $kind ->\n    [wine] Wine\n    [proton] Pwoton\n   *[other] { $n }\n}\n",
            r#"{("kind", {"other", "proton", "wine"})}"#,
        ),
        ("a = { $kind } { $n }\n", "{}"),
        // Dropped in only one of the two places it's picked.
        (
            "a = { $n ->\n    [one] { $kind ->\n        [wine] Wine\n       *[other] Othew\n    }\n   *[other] { $kind ->\n        [whine] Wine\n       *[other] Othews\n    }\n}\n",
            r#"{("kind", {"other", "whine"}), ("kind", {"other", "wine"})}"#,
        ),
    ] {
        assert_eq!(check(engwish), [kinds(cases)], "{engwish}");
    }
}

#[test]
fn a_face_a_full_stop_would_follow_is_named() {
    let ends = |engwish| check::faces(&beside("a = Saved\n", engwish), "");
    for (engwish, face) in [
        ("a = Saved :D\n", ":D"),
        ("a = Saved o.o\n", "o.o"),
        ("a = Saved nyaa\n", "nyaa"),
        ("a = { $x } TwT\n", "TwT"),
        ("a = Saved (>w<)\n", "(>w<)"),
        ("a = Saved :-)\n", ":-)"),
        ("a = Saved ^^\n", "^^"),
        ("a = Saved <3\n", "<3"),
        ("a = Saved owo~\n", "owo~"),
        ("a = Saved XD\n", "XD"),
        ("a = Saved 0_0\n", "0_0"),
        (
            "a = { $n ->\n    [one] Saved :D\n   *[other] Saved >w<\n}\n",
            ":D",
        ),
    ] {
        assert_eq!(
            ends(engwish),
            [format!(
                "en-x-engwish/x.ftl: a ends in {face}, which `stopped` doesn't know"
            )],
            "{engwish}"
        );
    }
    for engwish in [
        "a = Saved >w<\n",
        "a = Saved :D now\n",
        "a = Saved...\n",
        "a = Saved to { $x }\n",
        "a = Saved --x\n",
        "a = Saved ->\n",
        "a = Saved <->\n",
        "a = Saved <DIR>\n",
        "a = Saved 3.0\n",
        "a = Saved 0.0\n",
        "a = Saved ---\n",
        "a = Saved two\n",
        "a = Saved (x)\n",
        "a = Saved ~\n",
        "a = Saved on Windows XP\n",
        "a = Saved :\n",
    ] {
        assert_eq!(ends(engwish), Vec::<String>::new(), "{engwish}");
    }
}

/// The problems `check::finished_sizes` has with a file of `source` and
/// en-US's `messages`, without the parts every one shares.
fn finished_sizes(source: &str, messages: &'static str, allowed: &str) -> Vec<String> {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("a.rs"), source).unwrap();
    std::fs::write(root.path().join("but.rs"), "fn a() { shared::size(1); }").unwrap();
    let place = format!("{}/", root.path().display());
    let catalog = Catalog {
        tag: "en-US",
        file: "en-US/a.ftl",
        source: messages,
    };
    check::finished_sizes(&[root.path()], "but.rs", &[catalog], allowed)
        .into_iter()
        .map(|problem| {
            problem.replace(&place, "").replace(
                " is a finished size or count; use text::size or text::grouped, or list the site with why",
                "",
            )
        })
        .collect()
}

#[test]
fn a_finished_size_or_count_is_named() {
    for (code, site) in [
        ("let a = crate::units::size(1);", r#"call "units::size""#),
        (
            "let a = shared::count_in(b, 1);",
            r#"call "shared::count_in""#,
        ),
        ("let a = b.map(units::size);", r#"call "units::size""#),
        (
            r#"let a = text!("id", size = units::size(1));"#,
            r#"call "units::size""#,
        ),
        ("use crate::units::size as a;", r#"import "units::size""#),
        ("use crate::{a, shared::*};", r#"import "shared::*""#),
        (r#"let a = "over 32 MiB";"#, r#"string "over 32 MiB""#),
        (r#"let a = format!("{b} MB.");"#, r#"string "{b} MB.""#),
        (r#"let a = "{b:.1}GiB";"#, r#"string "{b:.1}GiB""#),
    ] {
        let source = format!("fn a() {{\n{code}\n}}");
        assert_eq!(
            finished_sizes(&source, "", ""),
            [format!("a.rs:2: {site}")],
            "{code}"
        );
    }
    let messages = "# 1 GiB\na = Fine\nb =\n    { $n ->\n        [one] { $n } MiB\n       *[other] No\n    }\n";
    assert_eq!(
        finished_sizes("", messages, ""),
        [r#"en-US/a.ftl:5: message "b""#]
    );
}

#[test]
fn what_only_looks_like_a_finished_size_is_not_named() {
    for code in [
        "let a = text::size(1) + units::hex(b) + a.size() + size(1);",
        "/// Like 3 MiB.\nfn b() {}",
        "#[cfg(test)]\nmod tests { use shared::size; fn a() { units::size(1); \"1 B\"; } }",
        r#"let a = ["MiB", "a MiB", "32 MiBs", "3 Bytes", "{b}"];"#,
    ] {
        let source = format!("fn a() {{\n{code}\n}}");
        assert_eq!(
            finished_sizes(&source, "a = { $size } Big\n", ""),
            Vec::<String>::new(),
            "{code}"
        );
    }
    let allowed = "a.rs: string \"{b} MB\": a log line\n";
    let source = r#"fn a() { format!("{b} MB"); }"#;
    assert_eq!(finished_sizes(source, "", allowed), Vec::<String>::new());
}
