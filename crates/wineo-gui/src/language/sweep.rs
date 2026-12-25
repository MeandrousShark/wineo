//! The pseudo sweep's check: under `en-x-pseudo` every message comes out
//! accented, stretched, and in brackets, so text on screen outside brackets
//! never went through a catalog.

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

/// Names that stay as they are wherever they show: the app's, and those of
/// stores, emulators, and other programs, as stores' names from core do.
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
];

/// Each of `texts` that shows words outside a catalog's brackets. `data` is
/// what the fixture supplied, like game titles, environment names, tags,
/// and paths, which show as typed in every language; each is taken out
/// wherever it appears before looking for words.
pub(crate) fn unbracketed(texts: &[String], data: &[&str]) -> Vec<String> {
    let mut data = data.to_vec();
    data.extend(PRODUCTS);
    data.extend(wineo_core::source::Store::ALL.map(wineo_core::source::Store::label));
    // A built-in theme's name is a name, and stays as it is.
    data.extend(crate::theme::PRESETS.iter().map(|preset| preset.name));
    data.push(wineo_core::version::VERSION);
    // Each language is named in itself, the way the Language picker lists
    // it.
    data.extend(wineo_l10n::listed().map(|language| language.name));
    texts
        .iter()
        .filter(|text| !KEPT.contains(&text.trim()) && !is_color(text))
        .filter(|text| !clamped_data(text, &data))
        .filter(|text| has_words(&outside(&without(text, &data))))
        .cloned()
        .collect()
}

/// Whether `text` has a word the pseudo-locale left alone that isn't in
/// `data` or a product's name.
fn unaccented(text: &str, data: &[&str]) -> bool {
    let known: Vec<&str> = data.iter().chain(PRODUCTS).copied().collect();
    let plain = |c: char| {
        if c.is_ascii_alphabetic() { c } else { ' ' }
    };
    !KEPT.contains(&text.trim())
        && has_words(&without(text, &known).chars().map(plain).collect::<String>())
}

/// A color as `#rrggbb`, which reads the same in every language.
fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Collects what each place shows outside brackets, so one run names every
/// miss at once.
pub(crate) struct Sweep {
    misses: Vec<String>,
    /// Core-composed values: review value cells, progress lines, and the
    /// like, which core words in English this plan. Each passes only as a
    /// whole text of its own, never as part of another, so one can't
    /// excuse a label beside it.
    core: Vec<String>,
    /// Whether words inside brackets count too: see `inside_brackets`.
    inside: bool,
}

impl Default for Sweep {
    /// Drops what views built before the sweep noted, so only the views it
    /// looks at count.
    fn default() -> Self {
        let _ = crate::ui::take_noted();
        let _ = crate::ui::take_glyphs();
        Self {
            misses: Vec::new(),
            core: Vec::new(),
            inside: false,
        }
    }
}

impl Sweep {
    /// Allows `values`, which core composed, as whole texts. Take them from
    /// the core call that makes them, never write them out. A value that
    /// reads as one of the app's own en-US messages is refused, so a label
    /// like "Galaxy" can't pass as core's.
    #[track_caller]
    pub(crate) fn core_composed<T: ToString>(&mut self, values: impl IntoIterator<Item = T>) {
        let messages = plain_messages();
        for value in values {
            let value = value.to_string();
            assert!(
                !messages.iter().any(|message| message == value.trim()),
                "{value:?} is the app's own en-US message, not a core-composed value"
            );
            self.core.push(value);
        }
    }

    /// Looks inside brackets as well, where a message's own words are all
    /// accented, so core's English in a sentence of the app's is a miss.
    /// What a view passes to its messages has to be in `data` then.
    pub(crate) fn inside_brackets(mut self) -> Self {
        self.inside = true;
        self
    }

    fn note(&mut self, place: &str, texts: &[String], data: &[&str]) {
        let texts: Vec<String> = texts
            .iter()
            .filter(|text| !self.core.iter().any(|value| value.trim() == text.trim()))
            .cloned()
            .collect();
        for text in unbracketed(&texts, data) {
            self.misses.push(format!("{place}: {text:?}"));
        }
        if self.inside {
            for text in texts.iter().filter(|text| unaccented(text, data)) {
                self.misses.push(format!("{place}, inside: {text:?}"));
            }
        }
    }

    /// Lays `element` out in `size` and notes what it shows outside
    /// brackets, besides `data`.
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

    /// Notes what `labels` show outside brackets, besides `data`, for
    /// labels a test makes itself, like a pick list type's `Display`.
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

/// The app's en-US messages that are plain text, with no placeable or
/// attribute, as they read on screen: a multi-line one's indented lines
/// joined with newlines.
fn plain_messages() -> Vec<String> {
    let mut found = Vec::new();
    for catalog in crate::language::CATALOGS
        .iter()
        .filter(|catalog| catalog.tag == "en-US")
    {
        let mut lines = catalog.source.lines().peekable();
        while let Some(line) = lines.next() {
            let Some((id, first)) = line.split_once(" =") else {
                continue;
            };
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                continue;
            }
            let mut parts: Vec<&str> = [first.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect();
            let mut attribute = false;
            while let Some(next) = lines.next_if(|next| next.starts_with(' ')) {
                attribute |= next.trim_start().starts_with('.');
                parts.push(next.trim());
            }
            let value = parts.join("\n");
            if !attribute && !value.is_empty() && !value.contains('{') {
                found.push(value);
            }
        }
    }
    found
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

/// `text` with `item` taken out where it stands as a whole word, so the
/// data "tool" can't take a leaked "Tools" down to a lone letter.
fn whole(text: &str, item: &str) -> String {
    let starts = item.chars().next().is_some_and(char::is_alphabetic);
    let ends = item.chars().next_back().is_some_and(char::is_alphabetic);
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
        kept.push_str(if glued { item } else { " " });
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
    fn a_word_inside_brackets_counts_when_asked() {
        let texts = ["[Þļåý hades~~]", "[Þļåý ~: [Ŀöåð hades] theirs]"].map(str::to_owned);
        let mut sweep = Sweep::default();
        sweep.labels("a row", &texts, &["hades"]);
        assert_eq!(sweep.misses, Vec::<String>::new());
        let mut sweep = Sweep::default().inside_brackets();
        sweep.labels("a row", &texts, &["hades"]);
        assert_eq!(
            sweep.misses,
            ["a row, inside: \"[Þļåý ~: [Ŀöåð hades] theirs]\""]
        );
        let mut sweep = Sweep::default().inside_brackets();
        sweep.labels("a row", &texts, &["hades", "theirs"]);
        assert_eq!(sweep.misses, Vec::<String>::new());
    }

    #[test]
    fn a_core_composed_value_passes_only_as_a_whole_text() {
        let mut sweep = Sweep::default();
        sweep.core_composed(["about 7 MiB (an estimate)".to_owned()]);
        let texts = [
            "about 7 MiB (an estimate)",
            "Unpacked: about 7 MiB (an estimate)",
        ]
        .map(str::to_owned);
        sweep.labels("a review", &texts, &[]);
        assert_eq!(
            sweep.misses,
            ["a review: \"Unpacked: about 7 MiB (an estimate)\""]
        );
    }

    #[test]
    #[should_panic(expected = "the app's own en-US message")]
    fn a_core_composed_value_cant_be_an_app_message() {
        Sweep::default().core_composed([crate::language::tr!("tray-quit")]);
    }

    #[test]
    #[should_panic(expected = "the app's own en-US message")]
    fn a_core_composed_value_cant_be_a_multi_line_app_message() {
        Sweep::default().core_composed([crate::language::tr!("remove-explain")]);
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
