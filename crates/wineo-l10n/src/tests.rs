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
    assert_eq!(system(&[("LANG", "en_GB.UTF-8@euro")]), Some("en-US"));
    assert_eq!(system(&[("LANG", "de_DE.UTF-8")]), None);
    // Nothing ships in German, so only the region-less fallback to English
    // shows the conversion; `en_GB.UTF-8` must reach `en-US` through it.
    assert_eq!(resolved(&[("LANG", "de_DE.UTF-8")], None), "en-US");
    assert_eq!(
        resolved(&[("LANG", "de_DE.UTF-8"), ("LANGUAGE", "en_GB")], None),
        "en-US"
    );
    assert_eq!(resolved(&[("LANG", "en_GB.UTF-8@euro")], None), "en-US");
    assert_eq!(
        resolved(
            &[("LANG", "de_DE.UTF-8"), ("LANGUAGE", "en-x-pirate")],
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
            &[("LC_ALL", "C"), ("LANG", "de_DE.UTF-8"), pirate_language],
            None
        ),
        "en-US"
    );
    assert_eq!(
        resolved(
            &[
                ("LC_ALL", ""),
                ("LC_MESSAGES", "C"),
                ("LANG", "de_DE"),
                pirate_language
            ],
            None
        ),
        "en-US"
    );
    assert_eq!(
        resolved(
            &[("LC_MESSAGES", "de_DE"), ("LANG", "C"), pirate_language],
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
            &[("LANG", "en_US.UTF-8"), ("LANGUAGE", "de:en-x-pirate:fr")],
            None
        ),
        "en-x-pirate"
    );
    // Entries nothing matches fall through to the locale itself.
    assert_eq!(
        resolved(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "de::fr")], None),
        "en-US"
    );
}

#[test]
fn british_english_gets_us_english() {
    assert_eq!(
        matching("en-GB").map(|language| language.tag),
        Some("en-US")
    );
    assert_eq!(matching("en").map(|language| language.tag), Some("en-US"));
    assert_eq!(
        matching("EN-us").map(|language| language.tag),
        Some("en-US")
    );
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
    assert_eq!(resolved(&[], Some("de")), "en-US");
    assert_eq!(
        resolved(&[("WINEO_LANGUAGE", "de-AT")], Some("en-x-pirate")),
        "en-x-pirate"
    );
    assert_eq!(
        resolved(
            &[("LANGUAGE", "en-x-pirate"), ("LANG", "fr_FR")],
            Some("de")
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
            resolved(&[("LANGUAGE", "en-x-pirate"), ("LANG", "de_DE")], Some(bad)),
            "en-x-pirate",
            "{bad}"
        );
    }
}

#[test]
fn only_real_languages_are_listed() {
    let listed: Vec<(&str, &str)> = listed()
        .map(|language| (language.tag, language.name))
        .collect();
    assert_eq!(
        listed,
        [("en-US", "English"), ("en-x-pirate", "English (Pirate)")]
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
            tr!("day-date", month = title.as_str(), day = 4),
            "Half-Life 4"
        );
        assert_eq!(tr!("day-date", month = &title, day = 4_i8,), "Half-Life 4");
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

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

#[test]
fn shared_helpers_match_cores_english_byte_for_byte() {
    let zones = [
        TimeZone::UTC,
        TimeZone::fixed(jiff::tz::offset(-7)),
        TimeZone::fixed(jiff::tz::offset(13)),
    ];
    let now = ts("2026-03-01T06:30:00Z");
    with_language("en-US", || {
        let mut bytes = vec![0, 1, 2, 999, 1023, 1024, 1025, 1536, 10_000, 1_048_575];
        bytes.extend([1_288_490_189, 2_254_857_830, 320 * 1024 * 1024, u64::MAX]);
        bytes.extend((0..64).map(|shift| 1_u64 << shift));
        bytes.extend((0..64).map(|shift| (1_u64 << shift).wrapping_mul(3) / 2));
        bytes.extend((1..200).map(|n| n * 1_234_567_891));
        for bytes in bytes {
            assert_eq!(
                shared::size(bytes),
                wineo_core::units::size(bytes),
                "{bytes}"
            );
        }
        let mut seconds = vec![i64::MIN, -5, 0, 1, 59, 60, 61, 119, 3599, 3600, 3660];
        seconds.extend([95 * 3600, 107 * 3600 + 19 * 60, i64::MAX]);
        seconds.extend((0..400).map(|n| n * 997));
        for seconds in seconds {
            assert_eq!(
                shared::duration_hm(seconds),
                wineo_core::time::duration_hm(seconds),
                "{seconds}"
            );
        }
        let mut ago = vec![
            -100,
            0,
            1,
            59,
            60,
            61,
            3599,
            3600,
            47 * 3600 + 3599,
            48 * 3600,
        ];
        ago.extend((0..300).map(|n| n * 7919));
        ago.extend((0..200).map(|n| n * 86_399));
        for ago in ago {
            let then = now - jiff::SignedDuration::from_secs(ago);
            assert_eq!(
                shared::relative(now, then),
                wineo_core::time::relative(now, then),
                "{ago}"
            );
        }
        for zone in &zones {
            for hours in 0..(400 * 24) {
                let then = now - jiff::SignedDuration::from_hours(hours);
                assert_eq!(
                    shared::day_label(now, then, zone),
                    wineo_core::time::day_label(now, then, zone),
                    "{hours} h before {now} in {zone:?}"
                );
            }
        }
    });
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
fn every_shared_catalog_parses_and_pirate_matches_english() {
    assert_eq!(check::catalogs(SHARED), Vec::<String>::new());
}

#[test]
fn every_shared_message_is_used_and_every_use_exists() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert_eq!(check::usage(&[&source], SHARED), Vec::<String>::new());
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
        source: "a = Arr { $y }\nc = C\nyes-again = { $n ->\n   *[other] { $n }\n}\n",
    };
    let pseudo = Catalog {
        tag: "en-x-pseudo",
        file: "en-x-pseudo/gui.ftl",
        source: "",
    };
    let problems = check::catalogs(&[broken, english, pirate, pseudo]);
    let has = |needle: &str| problems.iter().any(|problem| problem.contains(needle));
    assert!(has("en-US/broken.ftl: "), "{problems:#?}");
    assert!(
        has("en-x-pirate: a takes {\"y\"}, but en-US's takes {\"x\"}"),
        "{problems:#?}"
    );
    assert!(has("en-x-pirate: b is missing"), "{problems:#?}");
    assert!(has("en-x-pirate: c isn't in en-US"), "{problems:#?}");
    assert!(
        has("en-US/gui.ftl: day-today is already in en-US/shared.ftl"),
        "{problems:#?}"
    );
    assert!(
        has("en-x-pseudo/gui.ftl: no shipped language en-x-pseudo"),
        "{problems:#?}"
    );
    assert!(!has("yes-again"), "{problems:#?}");
}

#[test]
fn the_usage_check_finds_unknown_unused_and_built_ids() {
    let dir = std::env::temp_dir().join(format!("wineo-l10n-usage-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("nested")).unwrap();
    let fake = "tr";
    std::fs::write(
        dir.join("nested/view.rs"),
        format!(
            "fn a() {{ {fake}!(\"used\"); }}\n// {fake}!(\"in-a-comment\")\nfn b() {{ {fake}!(\n    \"ghost\", n = 1); }}\nfn c(id: &str) {{ {fake}!(id); }}\nfn d() {{ wineo_l10n::{fake}!(\"day-today\"); str!(\"other\"); }}\n"
        ),
    )
    .unwrap();
    std::fs::write(dir.join("notes.txt"), format!("{fake}!(\"ignored\")")).unwrap();
    let english = Catalog {
        tag: "en-US",
        file: "en-US/gui.ftl",
        source: "used = Used\nidle = Idle\n",
    };
    let problems = check::usage(&[&dir], &[english]);
    std::fs::remove_dir_all(&dir).unwrap();
    let view = dir.join("nested/view.rs");
    assert_eq!(
        problems,
        [
            format!("{}:3: en-US has no message ghost", view.display()),
            format!("{}:5: tr! needs a literal message id", view.display()),
            "en-US: idle is never used".to_owned(),
        ]
    );
}
