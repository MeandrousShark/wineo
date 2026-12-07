//! The notes editor's wheel scrolling stops at the end of the text. This
//! drives iced's editor headless, as the notes dialog's text editor does, and
//! guards the patched cosmic-text in third_party/.

use iced::advanced::graphics::text::Editor;
use iced::advanced::text::editor::{Action, Editor as _};
use iced::advanced::text::highlighter::PlainText;
use iced::advanced::text::{LineHeight, Wrapping};
use iced::{Font, Pixels, Size};

const VIEW: Size = Size::new(400.0, 200.0);

fn layout(editor: &mut Editor) {
    // Matches the notes dialog's editor settings.
    editor.update(
        VIEW,
        Font::default(),
        Pixels(14.0),
        LineHeight::default(),
        Wrapping::WordOrGlyph,
        &mut PlainText,
    );
}

/// Wheels down `notches` times by `lines` each and checks the bottom of the
/// text never rises above the view's bottom, or the text's own height when
/// it is shorter than the view.
fn wheel_down(case: &str, text: &str, lines: i32, notches: usize) {
    let mut editor = Editor::with_text(text);
    layout(&mut editor);
    let buffer = editor.buffer();
    let rows: usize = buffer
        .lines
        .iter()
        .map(|line| line.layout_opt().map_or(0, Vec::len))
        .sum();
    let text_height = rows as f32 * buffer.metrics().line_height;
    let floor = VIEW.height.min(text_height) - 0.01;
    for notch in 1..=notches {
        editor.perform(Action::Scroll { lines });
        layout(&mut editor);
        let bottom = editor
            .buffer()
            .layout_runs()
            .last()
            .map_or(0.0, |run| run.line_top + run.line_height);
        assert!(
            bottom >= floor,
            "{case}: after {notch} scrolls the text ends at {bottom}, above {floor} \
             ({rows} rows, scroll {:?})",
            editor.buffer().scroll()
        );
    }
}

#[test]
fn one_long_paragraph() {
    wheel_down("one long paragraph", &"word ".repeat(400), 4, 50);
}

#[test]
fn three_row_paragraph_line_by_line() {
    wheel_down("three-row paragraph", &"word ".repeat(30), 1, 10);
}

#[test]
fn long_first_paragraph_then_short_ones() {
    let text = format!("{}\nshort\nshort", "word ".repeat(400));
    wheel_down("long first paragraph", &text, 4, 50);
}

#[test]
fn many_short_paragraphs() {
    let text = (0..40)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    wheel_down("many short paragraphs", &text, 4, 50);
}

#[test]
fn short_then_long_last_paragraph() {
    let text = format!("short\nshort\n{}", "word ".repeat(400));
    wheel_down("long last paragraph", &text, 4, 50);
}
