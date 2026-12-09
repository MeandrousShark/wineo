//! The pseudo sweep's check: under `en-x-pseudo` every message comes out
//! accented, stretched, and in brackets, so text on screen outside brackets
//! never went through a catalog.

/// Text that stays as it is in every language, shown whole: the words
/// printed on controller buttons, and the type specimen beside each theme.
const KEPT: &[&str] = &[
    "Aa", "L1", "R1", "L2", "R2", "L3", "R3", "Create", "Options", "C left", "C right", "ZL", "ZR",
    "LB", "RB", "LT", "RT", "LS", "RS", "View", "Menu", "Start",
];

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

/// A color as `#rrggbb`, which reads the same in every language.
fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Collects what each place shows outside brackets, so one run names every
/// miss at once.
pub(crate) struct Sweep(Vec<String>);

impl Default for Sweep {
    /// Drops what views built before the sweep noted, so only the views it
    /// looks at count.
    fn default() -> Self {
        let _ = crate::ui::take_noted();
        Self(Vec::new())
    }
}

impl Sweep {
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
        for text in unbracketed(&texts, data) {
            self.0.push(format!("{place}: {text:?}"));
        }
    }

    /// Notes what `labels` show outside brackets, besides `data`, for
    /// labels a test makes itself, like a pick list type's `Display`.
    pub(crate) fn labels(&mut self, place: &str, labels: &[String], data: &[&str]) {
        for text in unbracketed(labels, data) {
            self.0.push(format!("{place}: {text:?}"));
        }
    }

    #[track_caller]
    pub(crate) fn done(self) {
        assert!(
            self.0.is_empty(),
            "text that isn't from a catalog:\n{}",
            self.0.join("\n")
        );
    }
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
/// title is clamped, wherever its lines broke.
fn clamped_data(text: &str, data: &[&str]) -> bool {
    let Some(start) = text.strip_suffix("...") else {
        return false;
    };
    let start = start.replace('\n', " ");
    !start.trim().is_empty() && data.iter().any(|item| item.starts_with(start.trim_end()))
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
        rest = rest.replace(item, " ");
    }
    rest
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
                    "Half-Life\n2",
                    "3 / 10",
                    "x",
                    "wineo",
                    "Options",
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
                ],
                &["Half-Life 2"],
            ),
            [
                "Library",
                "[Ŝåṽé~] Cancel",
                "Saved: [Ŀöåð~]",
                "half-Life 2",
                "Half-Life 3..."
            ]
        );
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
