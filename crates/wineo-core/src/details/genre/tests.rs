use wineo_gog::gamesdb::Named;

use super::*;

fn tagged(tags: &[u32]) -> Record {
    Record {
        tags: tags.to_vec(),
        ..Record::default()
    }
}

/// `tag` at `place`, counted from 1, behind tags that mean nothing.
fn at_place(tag: u32, place: usize) -> Record {
    let mut tags = vec![1; 20];
    tags[place - 1] = tag;
    tagged(&tags)
}

fn named(names: &[&str]) -> Vec<Named> {
    names
        .iter()
        .map(|name| Named {
            id: None,
            name: (*name).into(),
        })
        .collect()
}

fn from_gamesdb(genres: &[&str], themes: &[&str]) -> (Vec<&'static str>, Vec<String>) {
    let record = Record {
        genres: named(genres),
        themes: named(themes),
        ..Record::default()
    };
    keys(&record)
}

fn keys(record: &Record) -> (Vec<&'static str>, Vec<String>) {
    let Genres { known, others } = Genres::of(record);
    (known.into_iter().map(Genre::key).collect(), others)
}

/// A key, its tags, and its genres and themes.
type Row = (
    &'static str,
    &'static [u32],
    &'static [&'static str],
    &'static [&'static str],
);

/// Plan 0094's table.
const TABLE: [Row; 20] = [
    ("action", &[19], &[], &["Action"]),
    ("adventure", &[21], &["Adventure", "Point-and-click"], &[]),
    ("rpg", &[122], &["Role-playing (RPG)"], &[]),
    (
        "strategy",
        &[9],
        &["Strategy", "Real Time Strategy (RTS)", "Tactical", "MOBA"],
        &[],
    ),
    ("simulation", &[599], &["Simulator"], &[]),
    ("sports", &[701], &["Sport"], &[]),
    ("racing", &[699], &["Racing"], &[]),
    ("casual", &[597], &[], &[]),
    ("indie", &[492], &["Indie"], &[]),
    ("mmo", &[128, 1754], &[], &[]),
    ("shooter", &[1774, 1663, 3814], &["Shooter"], &[]),
    ("platformer", &[1625, 5379, 5395, 3877], &["Platform"], &[]),
    ("puzzle", &[1664], &["Puzzle", "Quiz/Trivia"], &[]),
    ("fighting", &[1743, 4736, 6506], &["Fighting"], &[]),
    (
        "hack-and-slash",
        &[1646, 4158],
        &["Hack and slash/Beat 'em up"],
        &[],
    ),
    ("arcade", &[1773], &["Arcade", "Pinball"], &[]),
    ("music", &[1621, 1752], &["Music"], &[]),
    ("visual-novel", &[3799], &["Visual Novel"], &[]),
    ("horror", &[1667, 1721, 3978], &[], &["Horror"]),
    ("survival", &[1662, 1100689, 3978], &[], &["Survival"]),
];

#[test]
fn every_tag_and_name_means_what_the_table_says() {
    assert_eq!(Genre::ALL.map(Genre::key), TABLE.map(|row| row.0));
    for (key, tags, genres, themes) in TABLE {
        for tag in tags {
            let expected: Vec<&str> = TABLE
                .iter()
                .filter(|row| row.1.contains(tag))
                .map(|row| row.0)
                .collect();
            assert_eq!(keys(&tagged(&[*tag])).0, expected, "{tag}");
        }
        for name in genres {
            assert_eq!(from_gamesdb(&[name], &[]), (vec![key], vec![]), "{name}");
            // Case is all that may differ, and a genre is no theme.
            let shouted = name.to_uppercase();
            assert_eq!(from_gamesdb(&[&shouted], &[]).0, [key]);
            assert_eq!(from_gamesdb(&[], &[name]).0, [""; 0], "{name}");
        }
        for name in themes {
            assert_eq!(from_gamesdb(&[], &[name]), (vec![key], vec![]), "{name}");
        }
    }
}

#[test]
fn a_tag_counts_by_its_place() {
    for (row, (key, tags, ..)) in TABLE.into_iter().enumerate() {
        let last = if row < 10 { 15 } else { 10 };
        for place in [1, 10, 11, 15, 16, 20] {
            let has = keys(&at_place(tags[0], place)).0.contains(&key);
            assert_eq!(has, place <= last, "{key} at {place}");
        }
    }
}

#[test]
fn one_genre_from_several_names_shows_once() {
    assert_eq!(keys(&tagged(&[1774, 1663, 19])).0, ["action", "shooter"]);
    let (known, others) = from_gamesdb(&["Strategy", "MOBA", "Card", "Card"], &[]);
    assert_eq!(known, ["strategy"]);
    assert_eq!(others, ["Card"]);
}

/// Known or not is told by the name as it's shown, or it could be neither.
#[test]
fn a_name_is_cleaned_before_its_looked_up() {
    assert_eq!(
        from_gamesdb(&[" Indie ", "Rac\u{202e}ing\n", " Card "], &["\tHorror"]),
        (vec!["racing", "indie", "horror"], vec!["Card".into()])
    );
}

#[test]
fn only_gamesdbs_other_genres_show_and_go_last() {
    assert_eq!(keys(&tagged(&[1756, 4182])), (vec![], vec![]));
    assert_eq!(
        from_gamesdb(
            &[
                "Card & Board Game",
                "Indie",
                " \n",
                "Odd\u{202e}\u{1b}\nname "
            ],
            &["Fantasy", "Open world", "Action"],
        ),
        (
            vec!["action", "indie"],
            vec!["Card & Board Game".into(), "Odd name".into()]
        )
    );
}

#[test]
fn at_most_ten_show_with_wineos_own_first() {
    let others: Vec<String> = (0..12).map(|n| format!("Other {n}")).collect();
    let mut names: Vec<&str> = others.iter().map(String::as_str).collect();
    names.extend(["Racing", "Indie"]);
    let (known, shown) = from_gamesdb(&names, &["Action"]);
    assert_eq!(known, ["action", "racing", "indie"]);
    assert_eq!(shown, others[..7]);
    let every: Vec<&str> = TABLE.iter().flat_map(|row| row.2).copied().collect();
    let (known, shown) = from_gamesdb(&every, &["Action", "Horror"]);
    assert_eq!((known.len(), shown.len()), (10, 0));
}

#[test]
fn a_key_names_its_genre_and_each_has_a_name() {
    for genre in Genre::ALL {
        assert_eq!(Genre::from_key(genre.key()), Some(genre));
    }
    assert_eq!(Genre::from_key("Action"), None);
    assert_eq!(Genre::from_key("none"), None);
    let names = Genre::ALL.map(|genre| genre.name().to_string());
    assert_eq!(
        names,
        [
            "Action",
            "Adventure",
            "Role-playing",
            "Strategy",
            "Simulation",
            "Sports",
            "Racing",
            "Casual",
            "Indie",
            "Massively multiplayer",
            "Shooter",
            "Platformer",
            "Puzzle",
            "Fighting",
            "Hack and slash",
            "Arcade",
            "Music",
            "Visual novel",
            "Horror",
            "Survival",
        ]
    );
}
