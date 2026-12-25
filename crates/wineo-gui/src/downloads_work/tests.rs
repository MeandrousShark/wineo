use super::*;

/// A translation can say two warnings alike, or in another order.
#[test]
fn warnings_are_sorted_and_told_apart_by_their_english() {
    let warned = |english: &str, words: &str| (english.to_owned(), words.to_owned());
    let shown = said_once(vec![
        warned("b", "one"),
        warned("c", "same"),
        warned("a", "two"),
        warned("d", "same"),
        warned("b", "one"),
    ]);
    assert_eq!(shown, ["two", "one", "same", "same"]);
}
