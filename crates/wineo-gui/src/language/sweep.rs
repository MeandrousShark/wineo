//! The pseudo sweep's check: under `en-x-pseudo` every message comes out
//! accented, stretched, and in brackets, so text on screen outside brackets
//! never went through a catalog, and a plain word inside them is English a
//! message was handed.

use wineo_l10n::check::without_kinds;

/// Text that stays as it is in every language, shown whole: the type
/// specimen beside each theme. The words printed on controller buttons
/// stand only as the text of a glyph the view drew, through
/// `ui::note_glyph`.
const KEPT: &[&str] = &["Aa"];

/// The names, tags, and targets `library` holds.
pub(crate) const LIBRARY: &[&str] = &[
    "ystrad",
    "hades",
    "zembla-ost",
    "qorvel",
    "balatro",
    "vossk",
    "krelt",
    "Zandri",
    "pellix",
];

/// `filter_control::tests::library` with each name, tag, and target that's
/// an English word swapped for one no catalog holds, so the fixture's data
/// can't excuse a label that leaked.
pub(crate) fn library() -> Vec<crate::library::Card> {
    let foreign = |word: &str| {
        match word {
            "old-demo" => "ystrad",
            "papers-please" => "zembla-ost",
            "notepad" => "qorvel",
            "game" => "vossk",
            "rpg" => "krelt",
            "Indie" => "Zandri",
            "tool" => "pellix",
            other => other,
        }
        .to_owned()
    };
    let mut cards = crate::filter_control::tests::library();
    for card in &mut cards {
        card.name = foreign(&card.name);
        card.display_title = foreign(&card.display_title);
        for word in card.tags.iter_mut().chain(&mut card.targets) {
            *word = foreign(word);
        }
        card.default_target = card.default_target.as_deref().map(foreign);
    }
    cards.sort_by(|a, b| a.name.cmp(&b.name));
    cards
}

/// An error of core's, for a page to show where the test needs one. Its only
/// data is `ystrad`.
pub(crate) fn core_failure() -> wineo_core::text::Message {
    wineo_core::text::Message::top_error(&wineo_core::Error::UnknownEnvironment(
        "ystrad".to_owned(),
    ))
}

/// Names that stay as they are wherever they show: the app's, those of
/// stores, emulators, and other programs, as stores' names from core do, and
/// controller makes.
const PRODUCTS: &[&str] = &[
    "wineo",
    "Dolphin",
    "RetroArch",
    "Cemu",
    "PCSX2",
    "DuckStation",
    "PPSSPP",
    "RPCS3",
    "melonDS",
    "mGBA",
    "xemu",
    "Azahar",
    "Xbox",
    "PlayStation",
    "Nintendo",
];

/// What stays as it is wherever it shows: what the test supplied, names,
/// and wineo's version.
fn names<'a>(data: &[&'a str]) -> Vec<&'a str> {
    let mut data = data.to_vec();
    data.extend(PRODUCTS);
    data.extend(wineo_core::source::Store::ALL.map(wineo_core::source::Store::label));
    // A built-in theme's name is a name, and stays as it is.
    data.extend(crate::theme::PRESETS.iter().map(|preset| preset.name));
    data.push(wineo_core::version::VERSION);
    // Each language is named in itself, the way the Language picker lists
    // it.
    data.extend(wineo_l10n::listed().map(|language| language.name));
    data
}

/// Each of `texts` that shows words outside a catalog's brackets. `data` is
/// what the fixture supplied, like game titles, environment names, tags,
/// and paths, which show as typed in every language; each is taken out
/// wherever it appears before looking for words.
pub(crate) fn unbracketed(texts: &[String], data: &[&str]) -> Vec<String> {
    let data = names(data);
    texts
        .iter()
        .filter(|text| !KEPT.contains(&text.trim()) && !is_color(text))
        .filter(|text| !clamped_data(text, &data))
        .filter(|text| {
            // Either order may split a path the other takes whole: a name in
            // the middle of it, or a space.
            has_words(&outside(&without_kinds(&without(text, &data))))
                && has_words(&outside(&without(&without_kinds(text), &data)))
        })
        .cloned()
        .collect()
}

/// Whether `text` has a word the pseudo-locale left alone that isn't in
/// `data`, a name, or of a kind no language changes.
fn unaccented(text: &str, data: &[&str]) -> bool {
    let data = names(data);
    let plain = |text: String| text.replace(|c: char| !c.is_ascii_alphabetic(), " ");
    !KEPT.contains(&text.trim())
        && !is_color(text)
        && !clamped_data(text, &data)
        // Both orders, as in `unbracketed`.
        && has_words(&plain(without_kinds(&without(text, &data))))
        && has_words(&plain(without(&without_kinds(text), &data)))
}

/// A color as `#rrggbb`, which reads the same in every language.
fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Words a test may name as its data though a message says just that, and why
/// each is data there. Anything else has a word no catalog holds.
const COMMON: &[(&str, &str)] = &[
    ("Linux", "the platform's name, inside core's sentence"),
    ("wine", "the system runner's name in the Runner picker"),
    ("DXVK", "a component's name"),
    ("vkd3d", "a component's name"),
    ("GameMode", "a program's name"),
    (
        "Not a directory (os error 20)",
        "the system's words, which the `Not { $name }` chip also fits",
    ),
    (
        "Added Epic art: poster.",
        "what the Epic tests' own art step answers",
    ),
];

/// Collects what each place shows that no catalog worded, so one run names
/// every miss at once.
pub(crate) struct Sweep {
    misses: Vec<String>,
}

impl Default for Sweep {
    /// Drops what views built before the sweep noted, so only the views it
    /// looks at count.
    fn default() -> Self {
        let _ = crate::ui::take_noted();
        let _ = crate::ui::take_glyphs();
        Self { misses: Vec::new() }
    }
}

impl Sweep {
    #[track_caller]
    fn note(&mut self, place: &str, texts: &[String], data: &[&str]) {
        for item in data {
            assert!(
                COMMON.iter().any(|(word, _)| word == item) || !is_message(item),
                "{place}: {item:?} is a message of wineo's, not the test's data"
            );
        }
        for text in unbracketed(texts, data) {
            self.misses.push(format!("{place}: {text:?}"));
        }
        for text in texts.iter().filter(|text| unaccented(text, data)) {
            self.misses.push(format!("{place}, inside: {text:?}"));
        }
    }

    /// Lays `element` out in `size` and notes the words it shows that no
    /// catalog accented, besides `data`.
    #[track_caller]
    pub(crate) fn look<M>(
        &mut self,
        place: &str,
        element: iced::Element<'_, M>,
        size: iced::Size,
        data: &[&str],
    ) {
        let mut texts = crate::layout_probe::texts(element, size);
        assert!(!texts.is_empty(), "{place} shows nothing");
        // Tooltips, placeholders, and pick list labels, which no layout
        // reaches, as the view noted them while it was built and laid out.
        texts.extend(crate::ui::take_noted());
        // A word printed on a controller stands only as the text of a glyph
        // the view drew, once for each.
        for glyph in crate::ui::take_glyphs() {
            if let Some(at) = texts.iter().position(|text| *text == glyph) {
                texts.remove(at);
            }
        }
        self.note(place, &texts, data);
    }

    /// `look` for labels a test makes itself, like a pick list type's
    /// `Display`.
    #[track_caller]
    pub(crate) fn labels(&mut self, place: &str, labels: &[String], data: &[&str]) {
        self.note(place, labels, data);
    }

    #[track_caller]
    pub(crate) fn done(self) {
        assert!(
            self.misses.is_empty(),
            "text that isn't from a catalog:\n{}",
            self.misses.join("\n")
        );
    }
}

/// Whether `item` reads as a message of the app's or of core's.
fn is_message(item: &str) -> bool {
    let catalogs = [crate::language::CATALOGS, wineo_core::text::CATALOGS].concat();
    wineo_l10n::check::is_message(item, &catalogs)
}

/// `text` with every bracketed run taken out, nested ones included.
fn outside(text: &str) -> String {
    let mut depth = 0_usize;
    let mut kept = String::new();
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => {
                depth -= 1;
                // Keeps the words on either side apart.
                kept.push(' ');
            }
            _ if depth == 0 => kept.push(c),
            _ => {}
        }
    }
    kept
}

/// Whether `text` is one of `data` cut short with an ellipsis, as a long
/// title is clamped, wherever its lines broke. What's left is long enough
/// to be a clamp, so a word or two before an ellipsis, like `Saving...`,
/// isn't taken for the start of a title.
fn clamped_data(text: &str, data: &[&str]) -> bool {
    const SHORTEST: usize = 8;
    let Some(start) = text.strip_suffix("...") else {
        return false;
    };
    let start = start.replace('\n', " ");
    let start = start.trim_end();
    start.chars().count() >= SHORTEST
        && data
            .iter()
            .any(|item| item.len() > start.len() && item.starts_with(start))
}

/// `text` with each of `data` taken out wherever it appears, first, so
/// data holding brackets of its own, like core's `[env]`, goes whole, and
/// wherever its lines broke.
fn without(text: &str, data: &[&str]) -> String {
    // A clamped title breaks its lines where it fits.
    let mut rest = text.replace('\n', " ");
    // Longest first, so a name inside another doesn't split it.
    let mut data: Vec<&str> = data
        .iter()
        .copied()
        .filter(|item| !item.is_empty())
        .collect();
    data.sort_by_key(|item| std::cmp::Reverse(item.len()));
    for item in data {
        rest = whole(&rest, item);
    }
    rest
}

/// What `whole` leaves where data was, so what's glued behind it, like the
/// `/canceled` of `ystrad/canceled`, doesn't start a path of its own. A path
/// leaves the start of one, since what follows it is more of it.
const TAKEN: &str = "\u{1}";
const TAKEN_PATH: &str = "/\u{1}";

/// `text` with `item` taken out where it stands as a whole word, so the
/// data "tool" can't take a leaked "Tools" down to a lone letter.
fn whole(text: &str, item: &str) -> String {
    let starts = item.chars().next().is_some_and(char::is_alphabetic);
    let ends = item.chars().next_back().is_some_and(char::is_alphabetic);
    let taken = if item.starts_with('/') || item.starts_with("~/") {
        TAKEN_PATH
    } else {
        TAKEN
    };
    let mut kept = String::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(item) {
        let start = from + at;
        let end = start + item.len();
        let glued = (starts
            && text[..start]
                .chars()
                .next_back()
                .is_some_and(char::is_alphabetic))
            || (ends && text[end..].chars().next().is_some_and(char::is_alphabetic));
        kept.push_str(&text[from..start]);
        kept.push_str(if glued { item } else { taken });
        from = end;
    }
    kept.push_str(&text[from..]);
    kept
}

/// Whether `text` has two letters in a row, the shape of a word.
fn has_words(text: &str) -> bool {
    let mut run = 0;
    for c in text.chars() {
        if c.is_alphabetic() {
            run += 1;
            if run >= 2 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(texts: &[&str], data: &[&str]) -> Vec<String> {
        let texts: Vec<String> = texts.iter().map(|text| (*text).to_owned()).collect();
        unbracketed(&texts, data)
    }

    #[test]
    fn only_words_outside_brackets_and_data_count() {
        assert_eq!(
            found(
                &[
                    "[Ŀîƀŕåŕý~~]",
                    "[Ŀöåð] [Ŝåṽé~]",
                    "[Ŀéĝéñðåŕý, ƒŕöɱ [éþîç] ļéĝéñðåŕý~~]",
                    "Half-Life 2",
                    "~/Games/half-life",
                    "[Þļåý Half-Life 2~~]",
                    "Can't be set in [env]",
                    "Half-Life\n2: Episode...",
                    "Half-Life...",
                    "Half-Life\n2",
                    "3 / 10",
                    "x",
                    "wineo",
                    "Aa",
                    "#6d8cff",
                    "",
                ],
                &[
                    "Half-Life 2",
                    "Half-Life 2: Episode Two",
                    "~/Games/half-life",
                    "Can't be set in [env]",
                ],
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            found(
                &[
                    "Library",
                    "[Ŝåṽé~] Cancel",
                    "Saved: [Ŀöåð~]",
                    "half-Life 2",
                    "Half-Life 3...",
                    "Options",
                    "Half...",
                    "Tools",
                    "Hold",
                ],
                &["Half-Life 2", "Tool", "old"],
            ),
            [
                "Library",
                "[Ŝåṽé~] Cancel",
                "Saved: [Ŀöåð~]",
                "half-Life 2",
                "Half-Life 3...",
                "Options",
                "Half...",
                "Tools",
                "Hold",
            ]
        );
    }

    #[test]
    fn a_word_inside_brackets_counts() {
        let texts = ["[Þļåý hades~~]", "[Þļåý ~: [Ŀöåð hades] theirs]"].map(str::to_owned);
        let mut sweep = Sweep::default();
        sweep.labels("a row", &texts, &["hades"]);
        assert_eq!(
            sweep.misses,
            ["a row, inside: \"[Þļåý ~: [Ŀöåð hades] theirs]\""]
        );
        let mut sweep = Sweep::default();
        sweep.labels("a row", &texts, &["hades", "theirs"]);
        assert_eq!(sweep.misses, Vec::<String>::new());
    }

    /// The same English passed to a real message, and what a message may
    /// be handed: a name from the fixture, and a path, an address, a size,
    /// and a placeholder by their form.
    #[test]
    fn an_english_argument_is_caught_and_outside_text_isnt() {
        let said = |reason: &str| {
            wineo_l10n::with_language("en-x-pseudo", || [tr!("toast-warning", warning = reason)])
        };
        let misses = |reason: &str| {
            let mut sweep = Sweep::default();
            sweep.labels("a toast", &said(reason), &["ystrad"]);
            sweep.misses.len()
        };
        for planted in [
            "canceled",
            "the save failed",
            "ystrad is busy",
            "42 files",
            "/tmp/game is gone",
            "MiB",
            "{rom} is missing",
            "and/or",
            "ystrad/canceled",
            "/tmp/game\nFailed",
            "/tmp/game\tFailed",
        ] {
            assert_eq!(misses(planted), 1, "{planted}");
        }
        for outside in [
            "ystrad",
            "/tmp/game",
            "(~/Games/prefix)",
            "https://example.com/key.",
            "7 MiB / 1.5 GiB",
            "1,024 MiB",
            "/tmp/ystrad/Games/ystrad",
            "{rom}",
            "Steam",
        ] {
            assert_eq!(misses(outside), 0, "{outside}");
        }
        // A name with a space in it, at the end of a path under known data.
        let known = ["/tmp/root", "Disco Elysium"];
        for text in [
            "/tmp/root/Games/Disco Elysium",
            "[/tmp/root/Games/Disco Elysium~]",
        ] {
            assert!(!unaccented(text, &known), "{text}");
            assert_eq!(found(&[text], &known), Vec::<String>::new());
        }
        // Core's own sentence inside the app's, with the name it holds.
        let core = wineo_l10n::with_language("en-x-pseudo", || {
            tr!(
                "toast-warning",
                warning = crate::language::message(&core_failure()).whole()
            )
        });
        assert!(unaccented(&core, &[]), "{core}");
        assert!(!unaccented(&core, &["ystrad"]), "{core}");
    }

    #[test]
    fn wineos_own_sentences_arent_a_tests_data() {
        let explained = crate::language::tr!("remove-explain");
        assert!(explained.contains('\n'), "{explained}");
        for message in [
            explained.replace('\n', " "),
            explained,
            // One word, one with a value in it, and a shared one.
            crate::language::tr!("tray-quit"),
            crate::language::tr!("chip-not", name = "ystrad"),
            crate::language::tr!("day-yesterday"),
        ] {
            assert!(is_message(&message), "{message}");
        }
        let gone = wineo_core::Error::UnknownEnvironment("ystrad".to_owned()).to_string();
        assert!(is_message(&gone), "{gone}");
        for name in [
            "Disco Elysium",
            "Grand Theft Auto IV: The Complete Edition",
            "Rock, Paper, and Scissors",
            "~/Games/Offline Game",
        ] {
            assert!(!is_message(name), "{name}");
        }
    }

    #[test]
    #[should_panic(expected = "a message of wineo's")]
    fn a_core_sentence_cant_be_let_through() {
        let gone = wineo_core::Error::UnknownEnvironment("ystrad".to_owned()).to_string();
        Sweep::default().labels("a page", &[], &[&gone]);
    }

    #[test]
    fn a_real_message_comes_out_bracketed() {
        wineo_l10n::with_language("en-x-pseudo", || {
            assert_eq!(
                found(&[&crate::language::tr!("tray-quit")], &[]),
                Vec::<String>::new()
            );
        });
        assert_eq!(found(&[&crate::language::tr!("tray-quit")], &[]), ["Quit"]);
    }
}
