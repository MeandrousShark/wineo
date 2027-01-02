use std::time::{Duration, Instant};

use wineo_gog::gamesdb::{self, Platform};

use super::*;

const WITCHER: &[u8] =
    include_bytes!("../../../../wineo-gog/tests/gamesdb-fixtures/gog-1207664663.json");

fn check(cases: &[(&str, &str)]) {
    for (html, expected) in cases {
        let expected = (!expected.is_empty()).then_some(*expected);
        assert_eq!(summary(html).as_deref(), expected, "{html:?}");
    }
}

#[test]
fn a_page_as_a_summary_leaves_its_words() {
    let release = gamesdb::parse(WITCHER, Platform::Gog, "1207664663").unwrap();
    assert_eq!(
        summary(&release.summary.unwrap()).unwrap(),
        "A truly next-generation role playing game combining a mature, non-linear story with \
         a vast open world.\n\
         \n\
         The Witcher 3: Wild Hunt, the RPG epic with a mature, non-linear story that reacts to \
         your decisions, a vast open world with a living ecosystem, dynamic and tactical \
         combat, and stunning visuals, is available on GOG.com!\n\
         \n\
         The Witcher 3: Wild Hunt - Expansion Pass also available!\n\
         \n\
         The Expansion Pass secures your access to two epic adventures set in the vibrant world \
         of monster hunter Geralt of Rivia.\n\
         \n\
         BONUS: Extended soundtrack with 4 bonus tracks\n\
         Experience additional 11 minutes of music composed by Marcin Przyby\u{142}owicz and \
         the Polish folk-metal band Percival (named after one of the characters from The \
         Witcher novels)"
    );
}

#[test]
fn text_without_a_tag_keeps_its_lines() {
    check(&[
        ("\r\n \r\nOne\r\rtwo\r\n\n", "One\n\ntwo"),
        ("a\n\n\n\n  b", "a\n\n\n\n  b"),
        ("a\u{1b}[31mb\u{7}\tc\0", "a[31mb\tc"),
        ("a\u{202e}b\u{2066}c\u{200f}\u{61c}", "abc"),
        (" \u{202e}\n", ""),
        ("", ""),
    ]);
}

#[test]
fn a_less_than_that_starts_no_tag_stays() {
    for text in [
        "1 < 2",
        "I <3 you > all",
        "a << b >> c",
        "<",
        "</",
        "</ b>",
        "<!",
        "<!- a>",
        "<>",
        "x <= y >= z",
        "<\u{e9}>",
    ] {
        check(&[(text, text)]);
    }
}

#[test]
fn a_tag_goes_and_its_words_stay() {
    check(&[
        ("a <b>b</b>c <I class='x'>d</I>", "a bc d"),
        ("<a href=\"x\" title=\"1 > 0\">a</a>", "a"),
        ("<a title='\"' id='>'>a</a>", "a"),
        ("a<img src=x/>b", "ab"),
        ("<!DOCTYPE html><?xml version='1'?><html>a</html>", "a"),
        ("a<!-- <b> > \" -->b", "ab"),
        ("<!-->a<!-- c -->b", "ab"),
        ("a<!--->b<!-- c -->d", "abd"),
        ("a<!-->b", "ab"),
        // Named after no element it starts like.
        ("a<p-x z>b<br-x>c", "abc"),
        ("<b></b>", ""),
    ]);
}

#[test]
fn an_element_of_its_own_line_and_a_break_start_a_new_one() {
    check(&[
        ("<p>a</p><p>b</p>", "a\nb"),
        ("<p>a</p>\n<p>b</p>", "a\nb"),
        ("<p>a</p>\r\n<p>b</p>", "a\nb"),
        ("a<br>b<BR/>c<br />d", "a\nb\nc\nd"),
        ("a<br>\nb<br><br>c", "a\nb\n\nc"),
        ("a <ul>\n  <li>b</li>\n  <li>c</li>\n</ul> d", "a\nb\nc\nd"),
        ("a<div><div><h2>b</h2></div></div>c", "a\nb\nc"),
        ("<td>a</td><td>b</td>", "a\nb"),
        ("<li>a<li>b", "a\nb"),
        ("a<br><br><br>\n\n<br>b", "a\n\nb"),
        ("a<picture>b<link>c<param>d", "abcd"),
    ]);
}

#[test]
fn a_script_or_a_style_goes_with_its_text() {
    check(&[
        ("a<script>if (1<2) { '<b>' }</script>b", "ab"),
        ("a<STYLE type=x>p > b {}</Style >b", "ab"),
        ("a<script>x</scripts></style></script>b", "ab"),
        ("a<script>x</script>b<script>y</script>c", "abc"),
        ("a</script>b", "ab"),
        ("a<scripted>b", "ab"),
        ("a<script_x>b</script_x>c", "abc"),
        ("a<script>x = \"</script\" + \">\"; y</script>b", "ab"),
        ("a<script/>x</script\t>b", "ab"),
    ]);
}

#[test]
fn what_never_closes_takes_no_words_with_it() {
    check(&[
        ("a <b and the rest", "a <b and the rest"),
        ("a <b and <i>the</i> rest", "a <b and the rest"),
        ("<a href=\"x>a</a> \"b\" > c", "a \"b\" > c"),
        ("<a href=\"x>all of it", "all of it"),
        ("a<!-- b <i>c</i>", "a<!-- b c"),
        ("a<!-- b <!-- c <i>d</i>", "a<!-- b <!-- c d"),
        ("a<script>b <i>c</i>", "ab c"),
        ("a<script>b<script>c<style>d</style>e", "abce"),
        ("a<script>b</script", "ab</script"),
    ]);
}

#[test]
fn entities_are_decoded_once_and_after_the_tags_are_out() {
    check(&[
        ("&lt;b&gt;a&lt;/b&gt;", "<b>a</b>"),
        ("<i>&lt;b&gt;</i>", "<b>"),
        ("a &quot;b&quot; &amp; c", "a \"b\" & c"),
        ("&amp;lt;b&amp;gt;", "&lt;b&gt;"),
        ("&#39;&#x27;&#X41;", "''A"),
        ("Q&A; &unknown; & &", "Q&A; &unknown; & &"),
        (
            "&#xD800;&#99999999999;&#;&#+65;",
            "&#xD800;&#99999999999;&#;&#+65;",
        ),
        ("&&amp;", "&&"),
        ("&trade;&rsquo;", "\u{2122}\u{2019}"),
        ("a&#27;[31m&#x202e;b", "a[31mb"),
        ("<p>a</p>&nbsp;<p>b</p>", "a\n\nb"),
        ("&nbsp;", ""),
    ]);
}

#[test]
fn an_entity_is_at_most_32_bytes() {
    let zeros = |count| format!("&#{}65;", "0".repeat(count));
    assert_eq!(zeros(27).len(), 32);
    assert_eq!(decoded(&zeros(27)), "A");
    assert_eq!(decoded(&zeros(28)), zeros(28));
    // Cut in the middle of a character, which is no reason to panic.
    let text = format!("&{};", "\u{20ac}".repeat(11));
    assert_eq!(decoded(&text), text);
}

#[test]
fn a_summary_is_cut_once_everything_else_is_out() {
    let long = "\u{e9}".repeat(SUMMARY_MAX_CHARS);
    assert_eq!(summary(&long).as_ref(), Some(&long));
    assert_eq!(summary(&format!("{long}x")).as_ref(), Some(&long));
    let spaces = " ".repeat(SUMMARY_MAX_CHARS);
    assert_eq!(summary(&format!("{spaces}a")).as_deref(), Some("a"));
    assert_eq!(summary(&format!("{spaces}{long}")).as_ref(), Some(&long));
    assert_eq!(summary(&format!("a{spaces}b")).as_deref(), Some("a"));
    let tags = "<b></b>".repeat(SUMMARY_MAX_CHARS);
    assert_eq!(summary(&format!("{tags}a")).as_deref(), Some("a"));
}

/// The largest answer there can be. Going through it again for each piece
/// would take minutes.
#[test]
fn a_mebibyte_of_anything_takes_no_time() {
    for piece in [
        "&",
        "<",
        "<script>",
        "<style>",
        "<!--",
        "<a ",
        "<a \"",
        "<a '>",
        "</",
        "</script ",
        "<p> ",
        "<br>\n",
        " <p",
        "&#0",
        "<script></script>",
    ] {
        let text = piece.repeat(1024 * 1024 / piece.len());
        let started = Instant::now();
        summary(&text);
        let took = started.elapsed();
        assert!(took < Duration::from_secs(5), "{piece:?}: {took:?}");
    }
    // Spaces a tag looks back over, and then many more tags.
    let text = format!("a\n{}{}", " ".repeat(1 << 19), "<p>".repeat(1 << 17));
    let started = Instant::now();
    assert_eq!(summary(&text).as_deref(), Some("a"));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_name_is_one_clean_line() {
    for (raw, expected) in [
        (" A\tB\nC ", Some("A B C")),
        ("A\u{1b}\u{202e}B", Some("AB")),
        ("<b>&amp;</b>", Some("<b>&amp;</b>")),
        (" \u{202e}\u{1b}\n", None),
        ("", None),
    ] {
        assert_eq!(name(raw).as_deref(), expected, "{raw:?}");
    }
}

#[test]
fn a_name_is_cut_and_a_list_of_them_too() {
    let longest = "\u{e9}".repeat(NAME_MAX_CHARS);
    assert_eq!(name(&longest).as_ref(), Some(&longest));
    assert_eq!(name(&format!("{longest}x")).as_ref(), Some(&longest));
    // What's taken out doesn't count, and no space is left at the cut.
    assert_eq!(name(&format!("\u{202e}{longest}")).as_ref(), Some(&longest));
    let spaced = format!("{} b", "a".repeat(NAME_MAX_CHARS - 1));
    assert_eq!(name(&spaced), Some("a".repeat(NAME_MAX_CHARS - 1)));
    // A title someone typed is theirs.
    assert_eq!(line(&format!("{longest}x")), Some(format!("{longest}x")));

    let short = " \u{202e}A ".to_owned();
    let many = [" ".to_owned(), short.clone(), format!("{longest}x")];
    let kept = names(many.into_iter().chain((0..30).map(|n| n.to_string())));
    assert_eq!(kept[..3], [short, longest, "0".to_owned()]);
    assert_eq!(kept.len(), MAX_NAMES);
}
