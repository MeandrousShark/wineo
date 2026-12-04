//! Wrapped text cut to a number of lines, the last one ending in an
//! ellipsis when there is more. Like `fit_text`, the cut happens at layout
//! because only then is the width known, and it is kept until the text, the
//! width, or the font changes, so a redraw doesn't reshape the text.

use iced::advanced::text::Renderer as _;
use iced::advanced::widget::{Operation, text, tree};
use iced::advanced::{Layout, Widget, layout, mouse, renderer};
use iced::{Color, Element, Font, Length, Rectangle, Size};

pub(crate) fn clamp_text<'a, Message: 'a>(
    content: &'a str,
    size: f32,
    lines: usize,
    color: Color,
) -> Element<'a, Message> {
    Element::new(ClampText {
        content,
        size,
        lines,
        color,
    })
}

/// Laid out without a height limit, so a last line that lands a fraction
/// of a pixel past its caller's height is still shaped rather than dropped
/// along with its ellipsis. The caller clips it to the height it allows.
struct ClampText<'a> {
    content: &'a str,
    size: f32,
    lines: usize,
    color: Color,
}

type Paragraph = <iced::Renderer as iced::advanced::text::Renderer>::Paragraph;

#[derive(Default)]
struct State {
    paragraph: text::State<Paragraph>,
    cut: Option<Cut>,
}

struct Cut {
    content: String,
    key: Key,
    /// `None` when the whole text fits.
    shown: Option<String>,
}

/// Width, size, font, its `fonts::generation`, and the line count.
type Key = (u32, u32, Font, u64, usize);

impl Cut {
    /// The text to draw, cut again only when `content` or `key` changed.
    fn shown<'a>(cut: &'a mut Option<Cut>, content: &str, key: Key) -> &'a str {
        let fresh = cut
            .as_ref()
            .is_some_and(|cut| cut.key == key && cut.content == content);
        if !fresh {
            let (width, size, font, _, lines) = key;
            *cut = Some(Cut {
                content: content.to_owned(),
                key,
                shown: crate::tile_title::clamp(
                    content,
                    f32::from_bits(width),
                    f32::from_bits(size),
                    font,
                    lines,
                ),
            });
        }
        let cut = cut.as_ref().expect("cut just set");
        cut.shown.as_deref().unwrap_or(&cut.content)
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for ClampText<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut tree::Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width;
        let font = renderer.default_font();
        let key = (
            width.to_bits(),
            self.size.to_bits(),
            font,
            crate::fonts::generation(),
            self.lines,
        );
        let State { paragraph, cut } = tree.state.downcast_mut::<State>();
        let shown = Cut::shown(cut, self.content, key);
        let unbounded = layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY));
        let node = text::layout(
            paragraph,
            renderer,
            &unbounded,
            shown,
            text::Format {
                width: Length::Fill,
                size: Some(self.size.into()),
                wrapping: iced::widget::text::Wrapping::WordOrGlyph,
                ..text::Format::default()
            },
        );
        layout::Node::new(limits.resolve(Length::Fill, Length::Shrink, node.size()))
    }

    fn operate(
        &mut self,
        _tree: &mut tree::Tree,
        layout: Layout<'_>,
        _renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        // The whole text, which is what a screen reader should read.
        operation.text(None, layout.bounds(), self.content);
    }

    fn draw(
        &self,
        tree: &tree::Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        text::draw(
            renderer,
            style,
            layout.bounds(),
            tree.state.downcast_ref::<State>().paragraph.raw(),
            text::Style {
                color: Some(self.color),
            },
            viewport,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout_probe::{lay_out, relay_out, render};
    use iced::advanced::text::Paragraph as _;
    use iced::widget::container;
    use unicode_segmentation::UnicodeSegmentation as _;

    const LINES: usize = 8;
    const PANEL: f32 = 388.0;

    fn clamp(content: &str, width: f32) -> Option<String> {
        crate::tile_title::clamp(content, width, 14.0, Font::DEFAULT, LINES)
    }

    fn paragraph(content: &str, width: f32) -> Paragraph {
        crate::fonts::install_once();
        Paragraph::with_text(iced::advanced::text::Text {
            content,
            bounds: Size::new(width, f32::INFINITY),
            size: iced::Pixels(14.0),
            line_height: iced::advanced::text::LineHeight::default(),
            font: Font::DEFAULT,
            align_x: iced::advanced::text::Alignment::Default,
            align_y: iced::alignment::Vertical::Top,
            shaping: iced::advanced::text::Shaping::default(),
            wrapping: iced::widget::text::Wrapping::WordOrGlyph,
        })
    }

    /// The lines a text widget with `WordOrGlyph` wrapping draws `content` in.
    fn drawn(content: &str, width: f32) -> usize {
        paragraph(content, width).buffer().layout_runs().count()
    }

    /// Where the last line the panel draws of the whole of `content` ends.
    fn last_line_end(content: &str, width: f32) -> usize {
        let paragraph = paragraph(content, width);
        let run = paragraph.buffer().layout_runs().nth(LINES - 1).unwrap();
        let start: usize = content
            .split('\n')
            .take(run.line_i)
            .map(|line| line.len() + 1)
            .sum();
        start + run.glyphs.iter().map(|glyph| glyph.end).max().unwrap_or(0)
    }

    /// The cut fills the last line: it takes all `LINES` lines and ends on
    /// what the whole text draws there, either all of it or as much as
    /// leaves room for the ellipsis.
    fn assert_cut_at_last_line(content: &str, width: f32) -> String {
        let shown = clamp(content, width).expect("too long to fit");
        assert_eq!(drawn(&shown, width), LINES, "{shown:?}");
        let kept = shown.strip_suffix("...").expect("ends in an ellipsis");
        assert!(content.starts_with(kept), "{kept:?}");
        let line_end = last_line_end(content, width);
        assert!(kept.len() <= line_end, "{kept:?} runs past the last line");
        if kept == content[..line_end].trim_end() {
            return shown;
        }
        let rest = &content[kept.len()..];
        let skipped = rest.len() - rest.trim_start().len();
        let next = rest.trim_start().graphemes(true).next().expect("more text");
        let longer = &content[..kept.len() + skipped + next.len()];
        assert!(longer.len() <= line_end, "{longer:?} is past the last line");
        assert!(
            drawn(&format!("{longer}..."), width) > LINES,
            "{longer:?} would still fit"
        );
        shown
    }

    fn numbered(count: usize) -> String {
        (1..=count)
            .map(|line| format!("Line {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// One paragraph with no newlines, long enough to wrap well past eight
    /// lines in the panel.
    fn prose() -> String {
        let words = [
            "the", "quick", "brown", "fox", "jumps", "over", "a", "lazy", "dog",
        ];
        (0..150)
            .map(|index| words[index % words.len()])
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn draw(element: Element<'_, ()>, width: f32) -> Vec<u8> {
        let mut element = container(element).width(width).into();
        render(&mut element, Size::new(width, 200.0))
    }

    fn plain(content: String) -> Element<'static, ()> {
        iced::widget::text(content)
            .size(14)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            .color(Color::WHITE)
            .into()
    }

    #[test]
    fn notes_that_fit_are_shown_whole() {
        let notes = "Stuck on the third boss.\nTry the shield.";
        assert_eq!(clamp(notes, PANEL), None);
        assert_eq!(
            draw(clamp_text(notes, 14.0, LINES, Color::WHITE), PANEL),
            draw(plain(notes.to_owned()), PANEL)
        );
    }

    #[test]
    fn notes_of_exactly_the_limit_have_no_ellipsis() {
        assert_eq!(clamp(&numbered(LINES), PANEL), None);
        // A trailing newline adds only an empty line.
        assert_eq!(clamp(&format!("{}\n\n", numbered(LINES)), PANEL), None);
        // Eight lines made by wrapping alone.
        let prose = prose();
        let words: Vec<&str> = prose.split(' ').collect();
        let eight = (1..words.len())
            .rev()
            .map(|end| words[..end].join(" "))
            .find(|text| drawn(text, PANEL) == LINES)
            .expect("some prefix wraps to eight lines");
        assert_eq!(clamp(&eight, PANEL), None, "{eight:?}");
    }

    #[test]
    fn one_line_over_by_a_newline_ends_the_eighth_line_in_an_ellipsis() {
        let notes = numbered(LINES + 1);
        let shown = assert_cut_at_last_line(&notes, PANEL);
        assert_eq!(shown, format!("{}...", numbered(LINES)));
        assert_eq!(
            draw(clamp_text(&notes, 14.0, LINES, Color::WHITE), PANEL),
            draw(plain(shown), PANEL)
        );
    }

    #[test]
    fn notes_over_by_wrapping_alone_are_cut_on_the_last_drawn_line() {
        // Words, and one long word that breaks between letters and so
        // fills its lines to the edge, leaving the ellipsis no room.
        for notes in [prose(), "Supercalifragilistic".repeat(40)] {
            assert!(!notes.contains('\n'));
            let shown = assert_cut_at_last_line(&notes, PANEL);
            assert_eq!(
                draw(clamp_text(&notes, 14.0, LINES, Color::WHITE), PANEL),
                draw(plain(shown), PANEL)
            );
        }
    }

    #[test]
    fn the_cut_follows_the_width_it_is_laid_out_in() {
        let notes = &prose();
        let narrow = assert_cut_at_last_line(notes, 200.0);
        let wide = assert_cut_at_last_line(notes, 600.0);
        assert!(narrow.len() < wide.len(), "{narrow:?} vs {wide:?}");
        let shown = |tree: &tree::Tree| {
            let cut = tree.state.downcast_ref::<State>().cut.as_ref().unwrap();
            cut.shown.clone()
        };
        // One widget resized in place, as the panel is when the window is.
        let laid = lay_out(
            clamp_text::<()>(notes, 14.0, LINES, Color::WHITE),
            Size::new(200.0, 400.0),
        );
        let tree = laid.into_tree();
        assert_eq!(shown(&tree), Some(narrow));
        let laid = relay_out(
            clamp_text::<()>(notes, 14.0, LINES, Color::WHITE),
            tree,
            Size::new(600.0, 400.0),
        );
        assert_eq!(shown(&laid.into_tree()), Some(wide));
    }

    #[test]
    fn multi_byte_text_is_never_cut_inside_a_character() {
        // Clusters of several characters with no spaces between them, so
        // lines break inside runs of them and the ellipsis has to back off
        // into one: CJK, joined and toned emoji, flags, combining marks,
        // Hangul jamo, and a Devanagari conjunct.
        let cases = [
            "\u{3053}\u{308c}\u{306f}\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{30e1}\u{30e2}".repeat(80),
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{1f44d}\u{1f3fd}\u{1f1ef}\u{1f1f5}"
                .repeat(120),
            "e\u{301}a\u{308}o\u{302}".repeat(200),
            "\u{1100}\u{1161}\u{11a8}\u{0915}\u{094d}\u{0937}\u{093f}".repeat(200),
        ];
        for notes in cases {
            for width in (0..24).map(|step| 120.0 + 13.0 * step as f32) {
                let shown = assert_cut_at_last_line(&notes, width);
                let kept = shown.strip_suffix("...").unwrap();
                let whole: Vec<&str> = notes.graphemes(true).collect();
                let cut: Vec<&str> = kept.graphemes(true).collect();
                assert_eq!(cut[..], whole[..cut.len()], "{width}: {kept:?}");
            }
        }
    }

    #[test]
    fn no_whitespace_or_punctuation_comes_before_the_ellipsis() {
        // A link with nowhere to break, like a long query string.
        let url = "x".repeat(300);
        // A bullet whose long link wraps past the last line leaves only
        // "- " on it, and the ellipsis goes on the line before instead of
        // a line of its own.
        let bullet = format!("{}\n- {url}", numbered(LINES - 1));
        assert_eq!(
            clamp(&bullet, PANEL),
            Some(format!("{}...", numbered(LINES - 1)))
        );
        let tab = format!("{}\nfoo\t- {url}", numbered(LINES - 1));
        assert_eq!(
            clamp(&tab, PANEL),
            Some(format!("{}\nfoo...", numbered(LINES - 1)))
        );
    }

    #[test]
    fn a_blank_last_line_puts_the_ellipsis_on_the_line_above() {
        // The notes in scripts/acceptance-library.sh, whose eighth line is
        // blank.
        let notes = "Stuck on the third boss.\nTry the shield from the north tower.\n\nSave slots:\n1. Before the bridge\n2. After the lake\n3. Boss door\n\nRuns at 60 fps with DXVK.\nController works after a restart.\nThe launcher needs the 4 GB patch.\nLast line, past the cut.";
        let shown = clamp(notes, PANEL).unwrap();
        assert!(shown.ends_with("\n3. Boss door..."), "{shown:?}");
        assert_eq!(shown.lines().count(), 7);
    }

    #[test]
    fn a_zero_or_unbounded_width_is_cut_without_hanging() {
        let notes = numbered(LINES + 1);
        assert_eq!(
            clamp(&notes, f32::INFINITY),
            Some(format!("{}...", numbered(LINES)))
        );
        assert_eq!(clamp(&numbered(LINES), f32::INFINITY), None);
        assert!(clamp(&notes, 0.0).is_some_and(|shown| shown.ends_with("...")));
        // Too narrow for even the ellipsis on one or two lines, which the
        // doc comment says comes back alone.
        for lines in [1, 2] {
            let shown = crate::tile_title::clamp(&notes, 0.0, 14.0, Font::DEFAULT, lines);
            assert_eq!(shown.as_deref(), Some("..."));
        }
    }

    #[test]
    fn other_text_of_the_same_length_is_cut_again() {
        let first = prose();
        let second = first.replace("fox", "cat");
        assert_eq!(first.len(), second.len());
        let shown = |tree: &tree::Tree| {
            let cut = tree.state.downcast_ref::<State>().cut.as_ref().unwrap();
            cut.shown.clone()
        };
        let size = Size::new(PANEL, 400.0);
        let laid = lay_out(clamp_text::<()>(&first, 14.0, LINES, Color::WHITE), size);
        let tree = laid.into_tree();
        assert_eq!(shown(&tree), clamp(&first, PANEL));
        let laid = relay_out(
            clamp_text::<()>(&second, 14.0, LINES, Color::WHITE),
            tree,
            size,
        );
        assert_eq!(shown(&laid.into_tree()), clamp(&second, PANEL));
        assert_ne!(clamp(&first, PANEL), clamp(&second, PANEL));
    }
}
