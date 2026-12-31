//! wineo's own list of genres, and which of Steam's tags and GamesDB's genres
//! and themes mean each.

use super::saved::{Record, turns_text};
use crate::text::{Text, text};

/// The most shown for a game, those wineo doesn't know included.
const MOST: usize = 10;
/// A broad genre counts among this many of a game's most voted tags, and any
/// other among `NARROW_PLACES`. The last few are noisy: Portal 2's 14th is
/// FPS.
const BROAD_PLACES: usize = 15;
const NARROW_PLACES: usize = 10;

/// Its key is promised: more genres can come, and none changes meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Genre {
    Action,
    Adventure,
    Rpg,
    Strategy,
    Simulation,
    Sports,
    Racing,
    Casual,
    Indie,
    Mmo,
    Shooter,
    Platformer,
    Puzzle,
    Fighting,
    HackAndSlash,
    Arcade,
    Music,
    VisualNovel,
    Horror,
    Survival,
}

/// What means a genre. The names are GamesDB's.
struct Means {
    tags: &'static [u32],
    genres: &'static [&'static str],
    themes: &'static [&'static str],
}

impl Genre {
    /// In the order they're shown.
    pub const ALL: [Self; 20] = [
        Self::Action,
        Self::Adventure,
        Self::Rpg,
        Self::Strategy,
        Self::Simulation,
        Self::Sports,
        Self::Racing,
        Self::Casual,
        Self::Indie,
        Self::Mmo,
        Self::Shooter,
        Self::Platformer,
        Self::Puzzle,
        Self::Fighting,
        Self::HackAndSlash,
        Self::Arcade,
        Self::Music,
        Self::VisualNovel,
        Self::Horror,
        Self::Survival,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Action => "action",
            Self::Adventure => "adventure",
            Self::Rpg => "rpg",
            Self::Strategy => "strategy",
            Self::Simulation => "simulation",
            Self::Sports => "sports",
            Self::Racing => "racing",
            Self::Casual => "casual",
            Self::Indie => "indie",
            Self::Mmo => "mmo",
            Self::Shooter => "shooter",
            Self::Platformer => "platformer",
            Self::Puzzle => "puzzle",
            Self::Fighting => "fighting",
            Self::HackAndSlash => "hack-and-slash",
            Self::Arcade => "arcade",
            Self::Music => "music",
            Self::VisualNovel => "visual-novel",
            Self::Horror => "horror",
            Self::Survival => "survival",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|genre| genre.key() == key)
    }

    pub fn name(self) -> Text {
        match self {
            Self::Action => text!("core-genre-action"),
            Self::Adventure => text!("core-genre-adventure"),
            Self::Rpg => text!("core-genre-rpg"),
            Self::Strategy => text!("core-genre-strategy"),
            Self::Simulation => text!("core-genre-simulation"),
            Self::Sports => text!("core-genre-sports"),
            Self::Racing => text!("core-genre-racing"),
            Self::Casual => text!("core-genre-casual"),
            Self::Indie => text!("core-genre-indie"),
            Self::Mmo => text!("core-genre-mmo"),
            Self::Shooter => text!("core-genre-shooter"),
            Self::Platformer => text!("core-genre-platformer"),
            Self::Puzzle => text!("core-genre-puzzle"),
            Self::Fighting => text!("core-genre-fighting"),
            Self::HackAndSlash => text!("core-genre-hack-and-slash"),
            Self::Arcade => text!("core-genre-arcade"),
            Self::Music => text!("core-genre-music"),
            Self::VisualNovel => text!("core-genre-visual-novel"),
            Self::Horror => text!("core-genre-horror"),
            Self::Survival => text!("core-genre-survival"),
        }
    }

    fn places(self) -> usize {
        if self <= Self::Mmo {
            BROAD_PLACES
        } else {
            NARROW_PLACES
        }
    }

    fn means(self) -> Means {
        let (tags, genres, themes): (&[u32], &[&str], &[&str]) = match self {
            Self::Action => (&[19], &[], &["Action"]),
            Self::Adventure => (&[21], &["Adventure", "Point-and-click"], &[]),
            Self::Rpg => (&[122], &["Role-playing (RPG)"], &[]),
            Self::Strategy => (
                &[9],
                &["Strategy", "Real Time Strategy (RTS)", "Tactical", "MOBA"],
                &[],
            ),
            Self::Simulation => (&[599], &["Simulator"], &[]),
            Self::Sports => (&[701], &["Sport"], &[]),
            Self::Racing => (&[699], &["Racing"], &[]),
            Self::Casual => (&[597], &[], &[]),
            Self::Indie => (&[492], &["Indie"], &[]),
            // Massively Multiplayer, MMORPG
            Self::Mmo => (&[128, 1754], &[], &[]),
            // Shooter, FPS, Third-Person Shooter
            Self::Shooter => (&[1774, 1663, 3814], &["Shooter"], &[]),
            // Platformer, then 2D, 3D, and Precision Platformer
            Self::Platformer => (&[1625, 5379, 5395, 3877], &["Platform"], &[]),
            Self::Puzzle => (&[1664], &["Puzzle", "Quiz/Trivia"], &[]),
            // Fighting, 2D Fighter, 3D Fighter
            Self::Fighting => (&[1743, 4736, 6506], &["Fighting"], &[]),
            // Hack and Slash, Beat 'em up
            Self::HackAndSlash => (&[1646, 4158], &["Hack and slash/Beat 'em up"], &[]),
            Self::Arcade => (&[1773], &["Arcade", "Pinball"], &[]),
            // Music, Rhythm
            Self::Music => (&[1621, 1752], &["Music"], &[]),
            Self::VisualNovel => (&[3799], &["Visual Novel"], &[]),
            // Horror, Psychological Horror, Survival Horror
            Self::Horror => (&[1667, 1721, 3978], &[], &["Horror"]),
            // Survival, Open World Survival Craft, Survival Horror
            Self::Survival => (&[1662, 1100689, 3978], &[], &["Survival"]),
        };
        Means {
            tags,
            genres,
            themes,
        }
    }

    fn fits(self, record: &Record) -> bool {
        let means = self.means();
        let among =
            |names: &[&str], name: &str| names.iter().any(|known| known.eq_ignore_ascii_case(name));
        record
            .tags
            .iter()
            .take(self.places())
            .any(|tag| means.tags.contains(tag))
            || record
                .genres
                .iter()
                .any(|genre| among(means.genres, &genre.name))
            || record
                .themes
                .iter()
                .any(|theme| among(means.themes, &theme.name))
    }
}

/// A game's genres: wineo's own, and then GamesDB's others by their names,
/// each once. Steam's other tags and GamesDB's other themes, like Fantasy,
/// are no genres.
pub(super) fn genres(record: &Record) -> (Vec<Genre>, Vec<String>) {
    let known: Vec<Genre> = Genre::ALL
        .into_iter()
        .filter(|genre| genre.fits(record))
        .take(MOST)
        .collect();
    let is_known = |name: &str| {
        Genre::ALL.iter().any(|genre| {
            let names = genre.means().genres;
            names.iter().any(|known| known.eq_ignore_ascii_case(name))
        })
    };
    let mut others: Vec<String> = Vec::new();
    for genre in &record.genres {
        if known.len() + others.len() == MOST {
            break;
        }
        if let Some(name) = shown_name(&genre.name)
            && !is_known(&name)
            && !others.contains(&name)
        {
            others.push(name);
        }
    }
    (known, others)
}

/// A name from a source on one line, with nothing in it that a terminal or
/// the text around it would act on. None when nothing is left.
pub(super) fn shown_name(name: &str) -> Option<String> {
    let spaced: String = name
        .chars()
        .filter(|c| !turns_text(*c))
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect();
    let name = spaced.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests;
