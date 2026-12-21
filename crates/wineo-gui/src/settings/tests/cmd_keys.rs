//! Cmd+S as macOS sends it, with the letter as its text.

use iced::keyboard::Modifiers;
use iced::mouse::{Button, Cursor, Event as Mouse};

use super::*;
use crate::modifiers::Keys;
use crate::modifiers::tests::pretend;
use crate::shortcuts::translate::tests::Desk;

#[test]
fn cmd_s_in_a_field_saves_without_typing() {
    let _macos = pretend(Keys::MACOS);
    let (_root, paths) = setup();
    write(&paths, GAME);
    let mut app = open_app(&paths);
    let mut desk = Desk::new(&mut app);
    let field = |desk: &mut Desk, app: &App| {
        let fields = desk.fields(app);
        fields.first().expect("a text field").clone()
    };
    let at = Cursor::Available(field(&mut desk, &app).1.center());
    for event in [
        Mouse::ButtonPressed(Button::Left),
        Mouse::ButtonReleased(Button::Left),
    ] {
        let _ = desk.send(&mut app, iced::Event::Mouse(event), at);
    }
    desk.letter(&mut app, "q", Modifiers::empty());
    let typed = field(&mut desk, &app).0;
    assert!(typed.contains('q'), "{typed:?}");
    assert!(app.settings.as_ref().unwrap().is_dirty());

    desk.cmd(&mut app, "s");
    assert_eq!(field(&mut desk, &app).0, typed);
    assert!(!app.settings.as_ref().unwrap().is_dirty(), "Cmd+S saved");
    let mut saved = String::new();
    for file in [paths.library_file(), paths.environment_config("game")] {
        saved += &fs::read_to_string(file).unwrap_or_default();
    }
    assert!(saved.contains(&typed), "{typed:?} in {saved}");
}
