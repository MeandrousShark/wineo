//! Whether a game on Steam is the one GamesDB lists it for. A wrong rating is
//! worse than none, so the title and a developer both have to be the same.

use std::collections::HashSet;

use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::{DefaultIgnorableCodePoint, GeneralCategory, Script};
use icu_properties::{CodePointMapData, CodePointSetData};

use super::saved::Record;

/// With more numbers than this, there's no telling.
const MOST_NUMBERS: usize = 5;
/// Steam's type for a game.
const GAME: u32 = 0;
/// What a developer may have in its name in one place and not in another.
const COMPANY_WORDS: [&str; 15] = [
    "inc",
    "llc",
    "ltd",
    "limited",
    "gmbh",
    "co",
    "corp",
    "sa",
    "ab",
    "studio",
    "studios",
    "games",
    "entertainment",
    "interactive",
    "software",
];

/// The Steam numbers to look at for a game GamesDB described, without its
/// mistakes and each once. None at all when there are too many.
pub(super) fn numbers(game: &Record) -> Vec<u32> {
    let mut numbers = Vec::new();
    for id in &game.steam_ids {
        if let Some(number) = number(id)
            && !numbers.contains(&number)
        {
            numbers.push(number);
        }
    }
    if numbers.len() > MOST_NUMBERS {
        numbers.clear();
    }
    numbers
}

fn number(id: &str) -> Option<u32> {
    let is_number = id.bytes().all(|byte| byte.is_ascii_digit()) && !id.starts_with('0');
    is_number.then(|| id.parse().ok()).flatten()
}

/// Whether `steam` is the game that GamesDB says `game` is.
pub(super) fn is_same(game: &Record, steam: &Record) -> bool {
    steam.kind == Some(GAME)
        && share_one(&game.titles, &steam.titles, title)
        && share_one(&game.developers, &steam.developers, developer)
}

fn share_one(ours: &[String], theirs: &[String], fold: fn(&str) -> String) -> bool {
    let ours: HashSet<String> = ours.iter().map(|name| fold(name)).collect();
    theirs
        .iter()
        .map(|name| fold(name))
        .any(|name| !name.is_empty() && ours.contains(&name))
}

/// A title as it's compared. Empty when it has no letter or digit.
fn title(title: &str) -> String {
    words(title).concat()
}

/// A developer's name as it's compared.
fn developer(name: &str) -> String {
    let words = words(name);
    let is_kept = |word: &&String| !COMPANY_WORDS.contains(&word.as_str());
    let kept: String = words.iter().filter(is_kept).map(String::as_str).collect();
    if kept.is_empty() {
        words.concat()
    } else {
        kept
    }
}

/// The runs of letters and digits in `text`, without case and accents.
fn words(text: &str) -> Vec<String> {
    // Folding would make letters of these.
    let text = text.replace(['™', '®', '©'], "");
    let nfkd = DecomposingNormalizerBorrowed::new_nfkd();
    // Both ways, so that "ß" and "SS" are the same too.
    let cased: String = nfkd
        .normalize(&text)
        .chars()
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect();
    let mut words = vec![String::new()];
    let mut has_accents = false;
    for letter in nfkd.normalize(&cased).chars() {
        if CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(letter) {
            continue;
        }
        let is_kept = if is_mark(letter) {
            // In other scripts a mark makes another letter, as with the two
            // dots between "か" and "が".
            if has_accents {
                continue;
            }
            true
        } else {
            has_accents = matches!(
                CodePointMapData::<Script>::new().get(letter),
                Script::Latin | Script::Greek | Script::Cyrillic
            );
            letter.is_alphanumeric()
        };
        if is_kept {
            words.last_mut().expect("there's always one").push(letter);
        } else {
            words.push(String::new());
        }
    }
    words.retain(|word| word.chars().any(|letter| !is_mark(letter)));
    words
}

fn is_mark(letter: char) -> bool {
    matches!(
        CodePointMapData::<GeneralCategory>::new().get(letter),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}

#[cfg(test)]
mod tests;
