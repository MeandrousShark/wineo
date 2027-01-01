use super::*;

fn record(titles: &[&str], developers: &[&str]) -> Record {
    let owned = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    Record {
        titles: owned(titles),
        developers: owned(developers),
        kind: Some(GAME),
        ..Record::default()
    }
}

fn listing(ids: &[&str]) -> Vec<u32> {
    numbers(&Record {
        steam_ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        ..Record::default()
    })
}

#[test]
fn only_real_numbers_count_and_each_once() {
    assert_eq!(listing(&["292030", "steam_292030", "292030"]), [292_030]);
    assert_eq!(
        listing(&[
            "0",
            "07",
            "",
            "+7",
            "-7",
            " 7",
            "7 ",
            "1e3",
            "７",
            "4294967296"
        ]),
        [0; 0]
    );
    assert_eq!(listing(&["4294967295"]), [u32::MAX]);
}

#[test]
fn six_numbers_are_too_many_once_copies_and_mistakes_are_out() {
    let five = ["1", "2", "3", "4", "5"];
    assert_eq!(listing(&five), [1, 2, 3, 4, 5]);
    assert_eq!(listing(&[&five[..], &["5", "05", "x"]].concat()).len(), 5);
    assert_eq!(listing(&[&five[..], &["6"]].concat()), [0; 0]);
}

#[test]
fn nothing_is_read_after_the_sixth_number() {
    let six = ["1", "x", "2", "2", "3", "4", "5", "1", "6"];
    let more = std::iter::from_fn(|| panic!("it read on"));
    assert_eq!(numbers_in(six.into_iter().chain(more)), [0; 0]);
}

#[test]
fn case_is_folded_as_unicode_does_it() {
    for same in [
        ["Straße", "STRASSE", "STRAẞE"],
        ["ΣΑΣ", "σας", "σασ"],
        ["ǅ", "ǆ", "Ǆ"],
        ["ŉ", "ʼn", "ʼN"],
        ["Ꭰ", "ꭰ", "Ꭰ"],
    ] {
        assert_eq!(title(same[0]), title(same[1]), "{same:?}");
        assert_eq!(title(same[0]), title(same[2]), "{same:?}");
    }
    // The dotless one is another letter in Turkish, whatever its capital.
    for (ours, theirs) in [("Kır", "Kir"), ("Kır", "KIR"), ("ı", "I"), ("ı", "İ")] {
        assert_ne!(title(ours), title(theirs), "{ours} {theirs}");
    }
    assert_eq!(title("KIR"), title("Kir"));
}

#[test]
fn titles_are_the_same_without_case_accents_spaces_and_signs() {
    for (ours, theirs) in [
        ("NieR:Automata™", "nier automata"),
        ("Pokémon®", "POKEMON"),
        ("Street Fighter™ 6", "STREET FIGHTER 6"),
        ("Groß", "GROSS"),
        ("Ｆｉｎａｌ Ⅻ", "Final XII"),
        ("ΟΔΟΣ Α", "οδοςα"),
        ("ﾄﾞﾗｺﾞﾝ クエスト", "ドラゴンクエスト"),
        ("龍が如く５", "龍が如く5"),
    ] {
        assert_eq!(title(ours), title(theirs), "{ours}");
        assert!(!title(ours).is_empty());
    }
    for (ours, theirs) in [
        ("Portal", "Portal 2"),
        ("Hades", "Hades II"),
        ("Metro 2033", "Metro 2033 Redux"),
        ("龍が如く", "龍が如く2"),
        // These marks make another letter.
        ("か", "が"),
        ("ハ", "パ"),
        ("कि", "की"),
    ] {
        assert_ne!(title(ours), title(theirs), "{ours}");
    }
}

#[test]
fn a_developers_company_words_are_dropped_unless_nothing_is_left() {
    for (name, folded) in [
        ("CAPCOM Co., Ltd.", "capcom"),
        ("Shanghai Bokura Co.Ltd", "shanghaibokura"),
        ("Iron Gate AB", "irongate"),
        ("Valve Corp", "valve"),
        ("Foo Inc LLC Limited GmbH SA Studio Studios", "foo"),
        ("Foo Games Entertainment Interactive Software", "foo"),
        ("Gamesmith", "gamesmith"),
        ("Interactive Entertainment", "interactiveentertainment"),
        ("Studios", "studios"),
    ] {
        assert_eq!(developer(name), folded, "{name}");
    }
    // A title keeps them.
    assert_eq!(title("Two Point Studios"), "twopointstudios");
}

#[test]
fn the_type_a_title_and_a_developer_all_have_to_be_the_same() {
    let game = record(&["Doom (2016)", "DOOM"], &["Them", "id Software"]);
    let steam = record(&["Doom"], &["Us", "ID"]);
    assert!(is_same(&game, &steam));
    for kind in [Some(1), Some(4), Some(6), Some(14), None] {
        let steam = Record {
            kind,
            ..steam.clone()
        };
        assert!(!is_same(&game, &steam), "{kind:?}");
    }
    assert!(!is_same(&game, &record(&["Doom II"], &["id"])));
    assert!(!is_same(&game, &record(&["Doom"], &["Us"])));
}

#[test]
fn an_empty_name_is_never_the_same() {
    let full = |titles, developers| record(&[titles], &[developers]);
    assert!(!is_same(&full("!?", "Them"), &full("!?", "Them")));
    assert!(!is_same(&full("™", "Them"), &full("®", "Them")));
    assert!(!is_same(&full("Game", "..."), &full("Game", "...")));
    assert!(!is_same(&record(&["Game"], &[]), &record(&["Game"], &[])));
    assert!(!is_same(&record(&[], &["Them"]), &record(&[], &["Them"])));
}
