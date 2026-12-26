//! The Controller tab's type dropdown, the A and B swap, and the last button
//! pressed, on made-up pads.

use iced::Rectangle;
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Id, Operation};
use iced::window;
use wineo_core::library::{self, PadAction, PadButton, PadType};

use super::choice::{WINDOW, Window};
use super::controller::click_switch;
use super::*;
use crate::Message;
use crate::layout_probe::{lay_out, shown};
use crate::pad::{PadEvent, PadId, PadInfo, Raw, Style};
use crate::theme::Palette;

const SIZE: iced::Size = iced::Size::new(900.0, 3000.0);

fn save(paths: &Paths, page: &Page) -> load::Report {
    let form = &global_editor(page).form;
    load::save_global_page(paths, &form.edits(), form.library_edits(), None).unwrap()
}

fn draft(page: &Page) -> &library::Input {
    page.draft_input().expect("the global form")
}

fn write_library(paths: &Paths, text: &str) {
    fs::create_dir_all(paths.library_file().parent().unwrap()).unwrap();
    fs::write(paths.library_file(), text).unwrap();
}

fn library_text(paths: &Paths) -> String {
    fs::read_to_string(paths.library_file()).unwrap()
}

fn controller_tab(paths: &Paths) -> Page {
    let mut page = global_page(paths);
    let _ = page.update(paths, Event::Tab(Tab::Controller));
    page
}

#[test]
fn the_type_and_swap_start_automatic_and_off_and_save_by_themselves() {
    let (_root, paths) = setup();
    let mut page = controller_tab(&paths);
    assert_eq!(draft(&page).pad_type, None);
    assert!(!draft(&page).nintendo_swap_ab);
    assert_eq!(chosen(&page, &paths), "Automatic");
    let texts = page_texts(&page, &paths);
    for expected in [
        "Controller type",
        "What's printed on your buttons. wineo uses it for the icons and to know which button is A.",
        "Last button pressed",
        "None yet",
        "Confirm with the bottom button on Nintendo controllers",
    ] {
        assert!(texts.iter().any(|text| text == expected), "{texts:?}");
    }

    let _ = page.update(&paths, Event::GlobalPadType(Some(PadType::PlayStation)));
    assert!(page.can_save());
    assert_eq!(page.changes(), 1);
    assert_eq!(chosen(&page, &paths), "PlayStation");
    let _ = page.update(&paths, Event::GlobalPadType(None));
    assert!(!page.is_dirty());

    let _ = page.update(&paths, Event::GlobalNintendoSwap(true));
    assert!(page.can_save());
    assert_eq!(page.changes(), 1);
    let _ = page.update(&paths, Event::GlobalPadType(Some(PadType::Nintendo)));
    assert!(save(&paths, &page).failed.is_none());
    assert_eq!(
        library_text(&paths),
        "schema_version = 1\n\n[input]\ntype = \"nintendo\"\nnintendo_swap_ab = true\n"
    );

    let mut page = controller_tab(&paths);
    assert_eq!(draft(&page).pad_type, Some(PadType::Nintendo));
    assert!(draft(&page).nintendo_swap_ab);
    let _ = page.update(&paths, Event::GlobalPadType(None));
    assert_eq!(page.changes(), 1);
    assert!(save(&paths, &page).failed.is_none());
    assert_eq!(
        library_text(&paths),
        "schema_version = 1\n\n[input]\nnintendo_swap_ab = true\n"
    );
}

#[test]
fn a_type_picked_from_the_dropdown_reaches_the_draft() {
    let (_root, paths) = setup();
    let mut window = Window::new(app_in(&paths), WINDOW);
    window.focus(view::PAD_TYPE_ID);
    // Opens on Automatic, then one down.
    window.key(Named::ArrowDown);
    window.key(Named::ArrowDown);
    window.key(Named::Enter);
    assert_eq!(draft(window.page()).pad_type, Some(PadType::Xbox));
}

#[test]
fn an_unknown_type_shows_automatic_and_a_save_of_something_else_keeps_it() {
    let (_root, paths) = setup();
    write_library(
        &paths,
        "schema_version = 1\n\n[input]\ntype = \"steamdeck\"\n",
    );
    let mut page = controller_tab(&paths);
    assert_eq!(draft(&page).pad_type, None);
    assert!(!page.is_dirty());
    let _ = page.update(&paths, Event::GlobalHintBar(false));
    assert!(save(&paths, &page).failed.is_none());
    assert_eq!(
        library_text(&paths),
        "schema_version = 1\n\n[input]\ntype = \"steamdeck\"\nhint_bar = false\n"
    );
}

#[test]
fn a_type_or_swap_written_elsewhere_reaches_an_untouched_page() {
    let (_root, paths) = setup();
    let mut page = controller_tab(&paths);
    let _ = page.update(&paths, Event::GlobalHintBar(false));
    write_library(
        &paths,
        "schema_version = 1\n\n[input]\ntype = \"xbox\"\nnintendo_swap_ab = true\n",
    );
    let sequence = start_check(&mut page);
    let _ = page.update(
        &paths,
        Event::Checked(1, sequence, load::Texts::read_global(&paths)),
    );
    let _ = page.update(&paths, Event::Loaded(1, load::snapshot_global(&paths)));
    assert_eq!(draft(&page).pad_type, Some(PadType::Xbox));
    assert!(draft(&page).nintendo_swap_ab);
    assert_eq!(page.changes(), 1, "only the hint switch");
}

#[test]
fn the_type_and_swap_lock_with_the_controller_switch_and_reset_leaves_them() {
    let (_root, paths) = setup();
    write_library(
        &paths,
        "schema_version = 1\n\n[input]\ntype = \"xbox\"\nnintendo_swap_ab = true\n\n[input.buttons]\nfavorite = \"rs\"\n",
    );
    let mut page = controller_tab(&paths);
    let _ = page.update(&paths, Event::ResetButtons);
    assert!(draft(&page).buttons.is_empty());
    assert_eq!(draft(&page).pad_type, Some(PadType::Xbox));
    assert!(draft(&page).nintendo_swap_ab);

    let type_opens = |page: &Page| {
        element_ids(page, &paths)
            .iter()
            .any(|(id, _)| *id == Id::new(view::PAD_TYPE_ID))
    };
    assert!(type_opens(&page));
    let _ = page.update(&paths, Event::GlobalController(false));
    assert!(!type_opens(&page));
    page.notes = vec!["Installed DXVK 2.4".to_owned().into()];
    let _ = page.update(&paths, Event::GlobalPadType(None));
    let _ = page.update(&paths, Event::GlobalNintendoSwap(false));
    assert_eq!(draft(&page).pad_type, Some(PadType::Xbox));
    assert!(draft(&page).nintendo_swap_ab);
    assert_eq!(page.notes, ["Installed DXVK 2.4"]);
    // The switch draws as locked too: a click on it says nothing.
    let click = |page: &Page| click_switch(page, &paths, &view::nintendo_swap_switch());
    assert!(click(&page).is_empty());
    let _ = page.update(&paths, Event::GlobalController(true));
    let messages = click(&page);
    assert!(
        matches!(
            messages.as_slice(),
            [Message::Settings(Event::GlobalNintendoSwap(false))]
        ),
        "{messages:?}"
    );
}

#[test]
fn a_saving_page_ignores_the_type_and_swap_events() {
    let (_root, paths) = setup();
    let mut page = controller_tab(&paths);
    page.saving = true;
    page.notes = vec!["Installed DXVK 2.4".to_owned().into()];
    let _ = page.update(&paths, Event::GlobalPadType(Some(PadType::Xbox)));
    assert_eq!(draft(&page).pad_type, None);
    let _ = page.update(&paths, Event::GlobalNintendoSwap(true));
    assert!(!draft(&page).nintendo_swap_ab);
    assert_eq!(page.notes, ["Installed DXVK 2.4"]);
}

#[test]
fn a_chosen_type_labels_the_rows_at_once() {
    let (_root, paths) = setup();
    let mut page = controller_tab(&paths);
    page.pads = vec!["Xbox Wireless Controller".into()];
    let labels = |page: &Page| page_texts(page, &paths);
    assert!(labels(&page).iter().any(|text| text == "LB"));
    let _ = page.update(&paths, Event::GlobalPadType(Some(PadType::PlayStation)));
    assert!(labels(&page).iter().any(|text| text == "L1"));
    assert!(!labels(&page).iter().any(|text| text == "LB"));

    // A port keeps its own.
    page.pad_style = Style::GameCube;
    assert!(labels(&page).iter().any(|text| text == "C left"));
}

/// Global settings open on the Controller tab, a Switch pad connected, the
/// window focused.
fn app_in(paths: &Paths) -> App {
    let mut app = App::boot(paths.clone()).0;
    let switch_pro = PadInfo {
        name: "Nintendo Switch Pro Controller".into(),
        vendor: Some(0x057e),
        product: Some(0x2009),
    };
    let _ = app.update(Message::Pad(PadEvent::Connected(
        PadId::Gilrs(0),
        switch_pro,
    )));
    let id = app.main_window.unwrap();
    let _ = app.update(Message::Window(id, window::Event::Focused));
    let _ = app.open_global_settings();
    let generation = app.settings.as_ref().unwrap().generation;
    let _ = app.update(Message::Settings(Event::Loaded(
        generation,
        load::snapshot_global(paths),
    )));
    let _ = app.update(Message::Settings(Event::Tab(Tab::Controller)));
    app
}

fn page(app: &App) -> &Page {
    app.settings.as_ref().unwrap()
}

fn set(app: &mut App, event: Event) {
    let _ = app.update(Message::Settings(event));
}

fn press(app: &mut App, raw: Raw) {
    let _ = app.update(Message::Pad(PadEvent::Pressed(PadId::Gilrs(0), raw)));
    let _ = app.update(Message::Pad(PadEvent::Released(PadId::Gilrs(0), raw)));
}

/// Gives Favorite the button at `raw`.
fn choose(app: &mut App, raw: Raw) {
    set(app, Event::CaptureButton(PadAction::Favorite));
    assert_eq!(page(app).capturing(), Some(PadAction::Favorite));
    press(app, raw);
    assert_eq!(page(app).capturing(), None);
}

fn favorite_button(app: &App) -> Option<PadButton> {
    draft(page(app)).bindings().button(PadAction::Favorite)
}

/// Every focusable's id and bounds.
fn element_ids(page: &Page, paths: &Paths) -> Vec<(Id, Rectangle)> {
    use std::sync::{Arc, Mutex};
    struct Ids(Arc<Mutex<Vec<(Id, Rectangle)>>>);
    impl Operation for Ids {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
            if let Some(id) = id {
                self.0.lock().unwrap().push((id.clone(), bounds));
            }
        }
    }
    let found = Arc::new(Mutex::new(Vec::new()));
    lay_out(page.view(paths, Palette::DARK), SIZE).run(Box::new(Ids(found.clone())));
    found.lock().unwrap().clone()
}

/// What the type dropdown shows closed.
fn chosen(page: &Page, paths: &Paths) -> String {
    let _ = crate::ui::take_noted();
    drop(page.view(paths, Palette::DARK));
    let noted = crate::ui::take_noted();
    // The four choices, then the one shown.
    assert_eq!(noted.len(), 5, "{noted:?}");
    noted[4].clone()
}

/// The pixels in `area` of the page.
fn pixels(page: &Page, paths: &Paths, area: Rectangle) -> Vec<u8> {
    let drawn = crate::layout_probe::render(&mut page.view(paths, Palette::DARK), SIZE);
    let width = SIZE.width as usize;
    let mut found = Vec::new();
    for y in area.y as usize..(area.y + area.height) as usize {
        let row = &drawn[y * width * 4..][..width * 4];
        found.extend_from_slice(&row[area.x as usize * 4..(area.x + area.width) as usize * 4]);
    }
    found
}

/// What Favorite's row draws on its button.
fn row(app: &App, paths: &Paths) -> Vec<u8> {
    let remap = Id::from(view::remap_id(PadAction::Favorite));
    let (_, bounds) = element_ids(page(app), paths)
        .into_iter()
        .find(|(id, _)| *id == remap)
        .expect("Favorite's row");
    // Inside the button, so hover and focus edges stay out of it.
    pixels(
        page(app),
        paths,
        Rectangle {
            x: bounds.x + 4.0,
            y: bounds.y + 4.0,
            width: 60.0,
            height: bounds.height - 8.0,
        },
    )
}

/// What the last button's row draws beside its label.
fn last(app: &App, paths: &Paths) -> Vec<u8> {
    let texts = shown(page(app).view(paths, Palette::DARK), SIZE);
    let label = texts
        .iter()
        .find(|text| text.text == view::last_button_label())
        .expect("the last button's row");
    pixels(
        page(app),
        paths,
        Rectangle {
            x: label.bounds.x + 192.0,
            y: label.bounds.center_y().floor() - 12.0,
            width: 60.0,
            height: 24.0,
        },
    )
}

/// Whether `pixels` shows `color`.
fn has(pixels: &[u8], color: [u8; 3]) -> bool {
    pixels.chunks(4).any(|pixel| {
        pixel[..3]
            .iter()
            .zip(color)
            .all(|(found, wanted)| found.abs_diff(wanted) <= 3)
    })
}

/// The rows of a page where Favorite holds `button`, with no swap, so a
/// test can say what another row draws without naming pixels.
fn row_of(button: PadButton) -> Vec<u8> {
    let (_root, paths) = setup();
    let mut app = app_in(&paths);
    if let View::Global(editor) = &mut app.settings.as_mut().unwrap().view {
        editor.form.assign(PadAction::Favorite, button);
    }
    row(&app, &paths)
}

#[test]
fn a_button_chosen_with_the_swap_on_reads_as_the_other_with_it_off() {
    let (printed_a, printed_b) = (row_of(PadButton::A), row_of(PadButton::B));
    assert_ne!(printed_a, printed_b);

    // Chosen with the swap on, before it's saved: the row shows the button
    // pressed, and the file gets the one it trades with.
    let (_root, paths) = setup();
    let mut app = app_in(&paths);
    set(&mut app, Event::GlobalNintendoSwap(true));
    assert!(!app.input.nintendo_swap_ab);
    choose(&mut app, Raw::East);
    assert_eq!(favorite_button(&app), Some(PadButton::B));
    assert_eq!(row(&app, &paths), printed_a);
    set(&mut app, Event::GlobalNintendoSwap(false));
    assert_eq!(row(&app, &paths), printed_b);

    // The other way round.
    let (_root, paths) = setup();
    let mut app = app_in(&paths);
    choose(&mut app, Raw::East);
    assert_eq!(favorite_button(&app), Some(PadButton::A));
    assert_eq!(row(&app, &paths), printed_a);
    set(&mut app, Event::GlobalNintendoSwap(true));
    assert_eq!(row(&app, &paths), printed_b);
}

#[test]
fn an_unsaved_type_counts_for_choosing_and_revert_puts_it_back() {
    let (_root, paths) = setup();
    let mut app = app_in(&paths);
    // Taken for Xbox, the pad's bottom button is A, printed there or not,
    // and the swap leaves it alone.
    set(&mut app, Event::GlobalPadType(Some(PadType::Xbox)));
    choose(&mut app, Raw::South);
    assert_eq!(favorite_button(&app), Some(PadButton::A));
    // Left to wineo it's printed B.
    set(&mut app, Event::GlobalPadType(None));
    choose(&mut app, Raw::South);
    assert_eq!(favorite_button(&app), Some(PadButton::B));
    // Which the swap trades for A.
    set(&mut app, Event::GlobalNintendoSwap(true));
    choose(&mut app, Raw::South);
    assert_eq!(favorite_button(&app), Some(PadButton::A));
    set(&mut app, Event::GlobalPadType(Some(PadType::Xbox)));
    choose(&mut app, Raw::East);
    assert_eq!(favorite_button(&app), Some(PadButton::B));

    set(&mut app, Event::Revert);
    let draft = draft(page(&app));
    assert_eq!((draft.pad_type, draft.nintendo_swap_ab), (None, false));
    assert!(draft.buttons.is_empty());
    choose(&mut app, Raw::South);
    assert_eq!(favorite_button(&app), Some(PadButton::B));
}

#[test]
fn the_last_button_is_named_as_printed_and_follows_the_type() {
    let (_root, paths) = setup();
    // Back doesn't leave the general page, so any press can be checked.
    let mut app = app_in(&paths);
    let texts = page_texts(page(&app), &paths);
    assert!(texts.iter().any(|text| *text == view::last_button_none()));
    let labels = |app: &App, label: &str| {
        page_texts(page(app), &paths)
            .iter()
            .filter(|text| *text == label)
            .count()
    };
    // Page left's row, and then the last button's too.
    assert_eq!(labels(&app, "L"), 1);
    press(&mut app, Raw::LeftBumper);
    assert_eq!(labels(&app, "L"), 2);
    assert_eq!(labels(&app, &view::last_button_none()), 0);
    set(&mut app, Event::GlobalPadType(Some(PadType::Xbox)));
    assert_eq!(labels(&app, "LB"), 2);
    set(&mut app, Event::GlobalPadType(None));

    // The swap leaves the name alone: the bottom button still says B.
    press(&mut app, Raw::South);
    let bottom = last(&app, &paths);
    set(&mut app, Event::GlobalNintendoSwap(true));
    assert_eq!(last(&app, &paths), bottom);
    press(&mut app, Raw::East);
    let right = last(&app, &paths);
    assert_ne!(right, bottom);
    // Taken for Xbox the bottom one is A, and back to Nintendo it's B again
    // without another press.
    press(&mut app, Raw::South);
    set(&mut app, Event::GlobalPadType(Some(PadType::Xbox)));
    let as_xbox = last(&app, &paths);
    // Xbox's A is green and its B red.
    assert!(has(&as_xbox, [0x6c, 0xc0, 0x4a]));
    assert!(!has(&as_xbox, [0xe5, 0x34, 0x3b]));
    set(&mut app, Event::GlobalPadType(None));
    assert_eq!(last(&app, &paths), bottom);
}

fn connect(app: &mut App, pad: PadId, info: PadInfo) {
    let _ = app.update(Message::Pad(PadEvent::Connected(pad, info)));
}

fn leave(app: &mut App, pad: PadId) {
    let _ = app.update(Message::Pad(PadEvent::Disconnected(pad)));
}

fn xbox() -> PadInfo {
    PadInfo {
        name: "Xbox Wireless Controller".into(),
        vendor: Some(0x045e),
        product: Some(0x0b13),
    }
}

/// Whether the tab shows `label`, and whether its last button says none.
fn tab_shows(app: &App, paths: &Paths, label: &str) -> (bool, bool) {
    let texts = page_texts(page(app), paths);
    (
        texts.iter().any(|text| text == label),
        texts.iter().any(|text| *text == view::last_button_none()),
    )
}

#[test]
fn the_tab_follows_on_when_the_pad_pressed_last_leaves() {
    let (_root, paths) = setup();
    let mut app = app_in(&paths);
    let other = PadId::Gilrs(1);
    connect(&mut app, other, xbox());
    set(&mut app, Event::GlobalNintendoSwap(true));
    press(&mut app, Raw::LeftBumper);
    assert_eq!(tab_shows(&app, &paths, "L"), (true, false));
    let swapped = row_of(PadButton::Y);
    assert_eq!(row(&app, &paths), swapped);

    leave(&mut app, PadId::Gilrs(0));
    assert_eq!(page(&app).pad_style, Style::Xbox);
    assert_eq!(tab_shows(&app, &paths, "LB"), (true, true));
    assert_ne!(row(&app, &paths), swapped);
}

#[test]
fn the_tab_with_no_pad_left_shows_the_chosen_type_or_xbox() {
    let port = PadId::Adapter(0);
    for gamecube in [false, true] {
        let (_root, paths) = setup();
        write_library(
            &paths,
            "schema_version = 1\n\n[input]\ngamecube_adapter = true\n",
        );
        let mut app = app_in(&paths);
        let mut last = PadId::Gilrs(0);
        if gamecube {
            connect(&mut app, port, crate::pad::adapter::port_info(0));
            leave(&mut app, last);
            last = port;
        }
        let _ = app.update(Message::Pad(PadEvent::Pressed(last, Raw::LeftBumper)));
        let bumper = if gamecube { "L" } else { "ZL" };
        assert!(!tab_shows(&app, &paths, bumper).1, "{gamecube}");

        leave(&mut app, last);
        assert_eq!(tab_shows(&app, &paths, "LB"), (true, true), "{gamecube}");
        assert!(!tab_shows(&app, &paths, "C left").0, "{gamecube}");
        set(&mut app, Event::GlobalPadType(Some(PadType::PlayStation)));
        assert_eq!(tab_shows(&app, &paths, "L1"), (true, true), "{gamecube}");
    }
}

#[test]
fn turning_the_adapter_off_takes_its_pad_off_the_tab_and_the_bar() {
    let (_root, paths) = setup();
    write_library(
        &paths,
        "schema_version = 1\n\n[input]\ngamecube_adapter = true\n",
    );
    let mut app = app_in(&paths);
    let port = PadId::Adapter(0);
    connect(&mut app, port, crate::pad::adapter::port_info(0));
    let _ = app.update(Message::Pad(PadEvent::Pressed(port, Raw::LeftBumper)));
    assert_eq!(page(&app).pad_style, Style::GameCube);
    assert_eq!(app.pad_hint, Some(Style::GameCube));
    assert!(page(&app).last_press.is_some());

    set(&mut app, Event::GlobalGamecubeAdapter(false));
    set(&mut app, Event::Save);
    let report = save(&paths, page(&app));
    let generation = page(&app).generation;
    set(&mut app, Event::Saved(generation, Ok(report)));
    set(
        &mut app,
        Event::Loaded(generation, load::snapshot_global(&paths)),
    );
    assert_eq!(app.pad_hint, Some(Style::Nintendo));
    assert_eq!(page(&app).pad_style, Style::Nintendo);
    assert_eq!(tab_shows(&app, &paths, "L"), (true, true));
    assert_eq!(page(&app).pads.len(), 1);
}

#[test]
fn letting_the_adapter_go_for_focus_leaves_the_tab_as_it_was() {
    use crate::pad::adapter::{Report, State, port_info};
    let port = PadId::Adapter(0);
    let report = |app: &mut App, report| {
        let _ = app.update(Message::Adapter(report));
    };
    let window = |app: &mut App, event| {
        let id = app.main_window.unwrap();
        let _ = app.update(Message::Window(id, event));
    };
    for other in [false, true] {
        for back in ["there", "port empty", "adapter gone"] {
            let case = format!("{other} {back}");
            let (_root, paths) = setup();
            write_library(
                &paths,
                "schema_version = 1\n\n[input]\ngamecube_adapter = true\n",
            );
            let mut app = app_in(&paths);
            if !other {
                leave(&mut app, PadId::Gilrs(0));
            }
            report(&mut app, Report::State(State::Held));
            report(
                &mut app,
                Report::Pad(PadEvent::Connected(port, port_info(0))),
            );
            for event in [
                PadEvent::Pressed(port, Raw::LeftBumper),
                PadEvent::Released(port, Raw::LeftBumper),
            ] {
                report(&mut app, Report::Pad(event));
            }
            let picture = |app: &App| {
                (
                    page(app).pad_style,
                    page(app).last_press,
                    tab_shows(app, &paths, "C left"),
                    row(app, &paths),
                )
            };
            let before = picture(&app);
            assert_eq!(before.0, Style::GameCube);
            assert_eq!(before.2, (true, false));

            window(&mut app, window::Event::Unfocused);
            report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
            report(&mut app, Report::State(State::Free));
            assert_eq!(picture(&app), before, "{case} unfocused");
            // The list still says what wineo holds.
            assert_eq!(page(&app).pads.len(), usize::from(other), "{case}");

            window(&mut app, window::Event::Focused);
            assert_eq!(picture(&app), before, "{case} refocused");
            match back {
                "there" => {
                    report(&mut app, Report::State(State::Held));
                    report(
                        &mut app,
                        Report::Pad(PadEvent::Connected(port, port_info(0))),
                    );
                    assert_eq!(picture(&app), before, "{case}");
                    continue;
                }
                "port empty" => {
                    report(&mut app, Report::State(State::Held));
                    report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
                }
                _ => report(&mut app, Report::State(State::Absent)),
            }
            let (kind, bumper) = if other {
                (Style::Nintendo, "L")
            } else {
                (Style::Xbox, "LB")
            };
            assert_eq!(page(&app).pad_style, kind, "{case}");
            assert_eq!(page(&app).last_press, None, "{case}");
            assert_eq!(tab_shows(&app, &paths, bumper), (true, true), "{case}");
        }
    }
}

#[test]
fn a_busy_adapter_moves_the_rows_to_the_pad_being_read() {
    use crate::pad::adapter::{Report, State, port_info};
    let port = PadId::Adapter(0);
    let report = |app: &mut App, report| {
        let _ = app.update(Message::Adapter(report));
    };
    let (_root, paths) = setup();
    write_library(
        &paths,
        "schema_version = 1\n\n[input]\ngamecube_adapter = true\n",
    );
    let mut app = app_in(&paths);
    report(
        &mut app,
        Report::Pad(PadEvent::Connected(port, port_info(0))),
    );
    report(
        &mut app,
        Report::Pad(PadEvent::Pressed(port, Raw::LeftBumper)),
    );
    let id = app.main_window.unwrap();
    let _ = app.update(Message::Window(id, window::Event::Unfocused));
    report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
    let _ = app.update(Message::Window(id, window::Event::Focused));
    let last_press = page(&app).last_press;

    report(&mut app, Report::State(State::Busy));
    assert_eq!(page(&app).pad_style, Style::Nintendo);
    assert!(!tab_shows(&app, &paths, "C left").0);
    // The last button stays: its port hasn't left.
    assert_eq!(page(&app).last_press, last_press);
}

#[test]
fn a_port_already_let_go_leaves_a_waiting_row_waiting() {
    use crate::pad::adapter::{Report, port_info};
    let port = PadId::Adapter(0);
    let report = |app: &mut App, report| {
        let _ = app.update(Message::Adapter(report));
    };
    let (_root, paths) = setup();
    write_library(
        &paths,
        "schema_version = 1\n\n[input]\ngamecube_adapter = true\n",
    );
    let mut app = app_in(&paths);
    report(
        &mut app,
        Report::Pad(PadEvent::Connected(port, port_info(0))),
    );
    let id = app.main_window.unwrap();
    let _ = app.update(Message::Window(id, window::Event::Unfocused));
    report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
    let _ = app.update(Message::Window(id, window::Event::Focused));

    set(&mut app, Event::CaptureButton(PadAction::Favorite));
    report(&mut app, Report::Pad(PadEvent::Disconnected(port)));
    assert_eq!(page(&app).capturing(), Some(PadAction::Favorite));
    // A connected pad leaving still ends the wait.
    leave(&mut app, PadId::Gilrs(0));
    assert_eq!(page(&app).capturing(), None);
}

#[test]
fn the_last_button_holds_while_the_tabs_switch_is_off() {
    let (_root, paths) = setup();
    let mut app = app_in(&paths);
    press(&mut app, Raw::LeftBumper);
    let held = page(&app).last_press;
    assert!(held.is_some());
    set(&mut app, Event::GlobalController(false));
    press(&mut app, Raw::RightBumper);
    assert_eq!(page(&app).last_press, held);
    set(&mut app, Event::GlobalController(true));
    press(&mut app, Raw::RightBumper);
    assert_ne!(page(&app).last_press, held);
}

#[test]
fn the_rest_of_the_app_follows_once_saved_without_another_press() {
    let (_root, paths) = setup();
    write_library(&paths, "schema_version = 1\n\n[input]\ntype = \"xbox\"\n");
    let mut app = app_in(&paths);
    // A press showed the bar before Settings opened over it.
    app.pad_hint = Some(Style::Nintendo);
    let confirm = |app: &App| app.pad_hints()[0].buttons[0];
    set(&mut app, Event::GlobalPadType(Some(PadType::Nintendo)));
    set(&mut app, Event::GlobalNintendoSwap(true));
    assert!(page(&app).can_save());
    assert_eq!(confirm(&app), PadButton::A);

    set(&mut app, Event::Save);
    let report = save(&paths, page(&app));
    let generation = page(&app).generation;
    set(&mut app, Event::Saved(generation, Ok(report)));
    set(
        &mut app,
        Event::Loaded(generation, load::snapshot_global(&paths)),
    );
    assert_eq!(confirm(&app), PadButton::B);
    app.settings = None;
    assert_eq!(
        app.pad_button(PadAction::Confirm),
        Some((Style::Nintendo, PadButton::B))
    );
}

#[test]
fn the_controller_tabs_new_labels_fit_at_400_in_every_language() {
    let mut languages = 0;
    for language in wineo_l10n::listed() {
        wineo_l10n::with_language(language.tag, || {
            let (_root, paths) = setup();
            let mut page = controller_tab(&paths);
            page.pads = vec!["Nintendo Switch Pro Controller".into()];
            for kind in std::iter::once(None).chain(PadType::ALL.map(Some)) {
                let _ = page.update(&paths, Event::GlobalPadType(kind));
                let texts = shown(
                    page.view(&paths, Palette::DARK),
                    iced::Size::new(400.0, 4000.0),
                );
                for wanted in [
                    view::pad_type_label(),
                    view::pad_type_note(),
                    view::last_button_label(),
                    view::last_button_none(),
                    view::nintendo_swap_switch(),
                ] {
                    let text = texts
                        .iter()
                        .find(|text| text.text == wanted)
                        .unwrap_or_else(|| panic!("{}: no {wanted}", language.tag));
                    assert!(
                        text.line <= text.bounds.width + 0.5,
                        "{}: {wanted} is cut: {text:?}",
                        language.tag
                    );
                    assert!(
                        text.bounds.x >= 0.0 && text.bounds.x + text.bounds.width <= 400.0,
                        "{}: {wanted} passes the edge: {text:?}",
                        language.tag
                    );
                }
            }
        });
        languages += 1;
    }
    assert!(languages >= 4);
}
