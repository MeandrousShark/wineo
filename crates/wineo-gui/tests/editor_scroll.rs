//! The notes editor's wheel scrolling stops at the end of the text. This
//! drives iced's editor headless, as the notes dialog's text editor does, and
//! guards the patched cosmic-text in third_party/.

use std::sync::Once;

use iced::advanced::graphics::text::{Editor, font_system};
use iced::advanced::text::editor::{Action, Editor as _};
use iced::advanced::text::highlighter::PlainText;
use iced::advanced::text::{LineHeight, Wrapping};
use iced::{Font, Pixels, Size};

const VIEW: Size = Size::new(400.0, 200.0);
/// Tall enough that every paragraph gets shaped, for counting rows.
const TALL: Size = Size::new(VIEW.width, 1.0e6);
const FONT: Font = Font::with_name("Noto Sans");

/// Leaves the app's bundled Noto Sans as the only font. With no fonts at all,
/// as in a clean build chroot, nothing wraps and the tests would pass even
/// without the patch; with the host's fonts, wrapping would vary by machine.
fn bundled_font_only() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let mut system = font_system().write().expect("font system lock");
        let db = system.raw().db_mut();
        let ids: Vec<_> = db.faces().map(|face| face.id).collect();
        for id in ids {
            db.remove_face(id);
        }
        db.load_font_data(include_bytes!("../fonts/NotoSans-Regular.ttf").to_vec());
        assert_eq!(db.len(), 1, "only the bundled face is loaded");
    });
}

fn layout(editor: &mut Editor, view: Size) {
    // Matches the notes dialog's editor settings.
    editor.update(
        view,
        FONT,
        Pixels(14.0),
        LineHeight::default(),
        Wrapping::WordOrGlyph,
        &mut PlainText,
    );
}

/// Wheels down `notches` times by `lines` each and checks the bottom of the
/// text never rises above the view's bottom, or the text's own height when
/// it is shorter than the view.
fn wheel_down(case: &str, text: &str, taller_than_view: bool, lines: i32, notches: usize) {
    bundled_font_only();
    let mut measure = Editor::with_text(text);
    layout(&mut measure, TALL);
    let buffer = measure.buffer();
    let rows: usize = buffer
        .lines
        .iter()
        .map(|line| line.layout_opt().expect("every line shaped").len())
        .sum();
    let text_height = rows as f32 * buffer.metrics().line_height;
    // Guards against passing vacuously when the text doesn't wrap as meant.
    if taller_than_view {
        assert!(rows > 1 && text_height > VIEW.height, "{case}: {rows} rows");
    } else {
        assert!(rows > 1 && text_height < VIEW.height, "{case}: {rows} rows");
    }
    let floor = VIEW.height.min(text_height) - 0.01;
    let mut editor = Editor::with_text(text);
    layout(&mut editor, VIEW);
    for notch in 1..=notches {
        editor.perform(Action::Scroll { lines });
        layout(&mut editor, VIEW);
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
    wheel_down("one long paragraph", &"word ".repeat(400), true, 4, 50);
}

#[test]
fn three_row_paragraph_line_by_line() {
    wheel_down("three-row paragraph", &"word ".repeat(30), false, 1, 10);
}

#[test]
fn long_first_paragraph_then_short_ones() {
    let text = format!("{}\nshort\nshort", "word ".repeat(400));
    wheel_down("long first paragraph", &text, true, 4, 50);
}

#[test]
fn many_short_paragraphs() {
    let text = (0..40)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    wheel_down("many short paragraphs", &text, true, 4, 50);
}

#[test]
fn short_then_long_last_paragraph() {
    let text = format!("short\nshort\n{}", "word ".repeat(400));
    wheel_down("long last paragraph", &text, true, 4, 50);
}
