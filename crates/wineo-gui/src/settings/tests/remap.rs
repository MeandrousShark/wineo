//! The Controller tab's remap rows: picking a button for an action,
//! swaps, Reset, the capture's cancels, and hand-edited files.

use std::time::{Duration, Instant};

use wineo_core::library::{PadAction, PadButton};

use super::*;

fn save(paths: &Paths, page: &Page) -> load::Report {
    let form = &global_editor(page).form;
    load::save_global_page(paths, &form.edits(), form.library_edits(), None).unwrap()
}

fn form(page: &mut Page) -> &mut global::Form {
    match &mut page.view {
        View::Global(editor) => &mut editor.form,
        _ => panic!("global form expected"),
    }
}

fn button(page: &Page, action: PadAction) -> Option<PadButton> {
    global_editor(page)
        .form
        .draft
        .input
        .bindings()
        .button(action)
}

fn write_library(paths: &Paths, text: &str) {
    fs::create_dir_all(paths.library_file().parent().unwrap()).unwrap();
    fs::write(paths.library_file(), text).unwrap();
}

/// The global page on the Controller tab, where the remap rows are.
fn controller_page(paths: &Paths) -> Page {
    let mut page = global_page(paths);
    let _ = page.update(paths, Event::Tab(Tab::Controller));
    page
}

fn capture(page: &mut Page, action: PadAction) {
    page.toggle_capture(action, Instant::now() + CAPTURE_FOR);
    assert_eq!(page.capturing(), Some(action));
}

#[test]
fn a_free_button_moves_the_action_and_saving_writes_only_that() {
    let (_root, paths) = setup();
    let mut page = controller_page(&paths);
    capture(&mut page, PadAction::Favorite);
    assert!(page.take_capture(PadButton::Rs));
    assert_eq!(page.capturing(), None);
    assert_eq!(button(&page, PadAction::Favorite), Some(PadButton::Rs));
    assert_eq!(button(&page, PadAction::Confirm), Some(PadButton::A));
    assert_eq!(page.changes(), 1);
    assert!(save(&paths, &page).failed.is_none());
    assert_eq!(
        fs::read_to_string(paths.library_file()).unwrap(),
        "schema_version = 1\n\n[input.buttons]\nfavorite = \"rs\"\n"
    );
    // No capture waiting, a press changes nothing.
    let mut page = controller_page(&paths);
    assert!(!page.take_capture(PadButton::A));
    assert!(!page.is_dirty());
}

#[test]
fn a_button_in_use_swaps_the_two_actions() {
    let (_root, paths) = setup();
    let mut page = controller_page(&paths);
    form(&mut page).assign(PadAction::Favorite, PadButton::A);
    assert_eq!(button(&page, PadAction::Favorite), Some(PadButton::A));
    assert_eq!(button(&page, PadAction::Confirm), Some(PadButton::Y));
    // Every other action keeps its own.
    for action in PadAction::ALL {
        if !matches!(action, PadAction::Favorite | PadAction::Confirm) {
            assert_eq!(button(&page, action), Some(action.default_button()));
        }
    }
    // Its own button again changes nothing; swapping back is no change.
    form(&mut page).assign(PadAction::Favorite, PadButton::A);
    assert_eq!(button(&page, PadAction::Favorite), Some(PadButton::A));
    form(&mut page).assign(PadAction::Favorite, PadButton::Y);
    assert!(global_editor(&page).form.draft.input.buttons.is_empty());
    assert!(!page.is_dirty());
}

#[test]
fn back_and_any_other_button_can_be_picked_for_an_action() {
    // The capture takes whatever is pressed, B included.
    let (_root, paths) = setup();
    let mut page = controller_page(&paths);
    capture(&mut page, PadAction::Confirm);
    assert!(page.take_capture(PadButton::B));
    assert_eq!(button(&page, PadAction::Confirm), Some(PadButton::B));
    assert_eq!(button(&page, PadAction::Back), Some(PadButton::A));
}

#[test]
fn reset_puts_every_action_back_and_saving_drops_the_table() {
    let (_root, paths) = setup();
    write_library(
        &paths,
        "schema_version = 1\n\n[input.buttons]\nfavorite = \"rs\"\nconfirm = \"x\"\n",
    );
    let mut page = controller_page(&paths);
    assert_eq!(button(&page, PadAction::Favorite), Some(PadButton::Rs));
    let _ = page.update(&paths, Event::ResetButtons);
    for action in PadAction::ALL {
        assert_eq!(button(&page, action), Some(action.default_button()));
    }
    assert_eq!(page.changes(), 1);
    assert!(save(&paths, &page).failed.is_none());
    assert_eq!(
        fs::read_to_string(paths.library_file()).unwrap(),
        "schema_version = 1\n"
    );
}

#[test]
fn a_hand_edited_duplicate_shows_unbound_and_a_pick_fixes_it() {
    let (_root, paths) = setup();
    // Favorite asks for Y, which confirm took first, and its own default
    // is Y too, so it's left without one.
    write_library(
        &paths,
        "schema_version = 1\n\n[input.buttons]\nconfirm = \"y\"\nfavorite = \"y\"\n",
    );
    let mut page = controller_page(&paths);
    assert_eq!(button(&page, PadAction::Confirm), Some(PadButton::Y));
    assert_eq!(button(&page, PadAction::Favorite), None);
    let texts = page_texts(&page, &paths);
    assert_eq!(
        texts
            .iter()
            .filter(|text| **text == view::unbound())
            .count(),
        1,
        "{texts:?}"
    );
    // Picking B for it moves Back, which takes its own default if free,
    // else the first free button: A, which confirm left.
    form(&mut page).assign(PadAction::Favorite, PadButton::B);
    let bindings = global_editor(&page).form.draft.input.bindings();
    assert_eq!(bindings.button(PadAction::Favorite), Some(PadButton::B));
    assert_eq!(bindings.button(PadAction::Back), Some(PadButton::A));
    assert_eq!(bindings.button(PadAction::Confirm), Some(PadButton::Y));
    assert!(
        PadAction::ALL
            .iter()
            .all(|action| bindings.button(*action).is_some())
    );
}

#[test]
fn unknown_actions_and_buttons_read_as_unset() {
    let (_root, paths) = setup();
    write_library(
        &paths,
        "schema_version = 1\n\n[input.buttons]\nteleport = \"a\"\nfavorite = \"zz\"\nmark = \"rs\"\n",
    );
    let page = controller_page(&paths);
    assert_eq!(button(&page, PadAction::Favorite), Some(PadButton::Y));
    assert_eq!(button(&page, PadAction::Mark), Some(PadButton::Rs));
    assert!(
        !page_texts(&page, &paths)
            .iter()
            .any(|text| *text == view::unbound())
    );
    assert!(!page.is_dirty());
}

#[test]
fn the_rows_show_each_action_its_button_and_the_waiting_one() {
    let (_root, paths) = setup();
    let mut page = controller_page(&paths);
    let texts = page_texts(&page, &paths);
    for action in PadAction::ALL {
        assert!(
            texts.iter().any(|text| *text == view::action_label(action)),
            "{action:?}"
        );
    }
    // Labels that are text, in Xbox terms until a pad says otherwise.
    for label in ["LB", "RB", "LT", "RT", "View", "Menu", "LS"] {
        assert!(texts.iter().any(|text| text == label), "{label}");
    }
    assert!(texts.iter().any(|text| *text == view::reset_buttons()));
    assert!(!texts.iter().any(|text| *text == view::capture_prompt()));
    page.pad_style = crate::pad::Style::PlayStation;
    let texts = page_texts(&page, &paths);
    assert!(texts.iter().any(|text| text == "L1"));
    capture(&mut page, PadAction::PageLeft);
    let texts = page_texts(&page, &paths);
    assert!(texts.iter().any(|text| *text == view::capture_prompt()));
    assert!(!texts.iter().any(|text| text == "L1"));
}

#[test]
fn the_same_row_again_stops_waiting_and_a_locked_page_never_waits() {
    let (_root, paths) = setup();
    let mut page = controller_page(&paths);
    capture(&mut page, PadAction::Mark);
    page.toggle_capture(PadAction::Mark, Instant::now() + Duration::from_secs(5));
    assert_eq!(page.capturing(), None);
    // Another row moves the wait there.
    capture(&mut page, PadAction::Mark);
    capture(&mut page, PadAction::Random);

    let mut page = controller_page(&paths);
    page.saving = true;
    page.toggle_capture(PadAction::Mark, Instant::now() + CAPTURE_FOR);
    assert_eq!(page.capturing(), None);

    // Only the Controller tab has the rows.
    for tab in Tab::ALL.into_iter().filter(|tab| *tab != Tab::Controller) {
        let mut page = controller_page(&paths);
        if tab == Tab::Advanced {
            let _ = show_advanced(&mut page, &paths);
        } else {
            let _ = page.update(&paths, Event::Tab(tab));
        }
        page.toggle_capture(PadAction::Mark, Instant::now() + CAPTURE_FOR);
        assert_eq!(page.capturing(), None, "{tab:?}");
    }
}

#[test]
fn anything_the_user_does_on_the_page_ends_the_wait() {
    let (_root, paths) = setup();
    let cancels = [
        Event::Tab(Tab::Appearance),
        Event::Gog(gog::Event::LoginOpen),
        Event::Gog(gog::Event::Login),
        Event::Gog(gog::Event::CopyLink),
        Event::Gog(gog::Event::Logout),
        Event::Save,
        Event::Revert,
        Event::Reload,
        Event::GlobalController(false),
        Event::ResetButtons,
        Event::MenuOpened,
    ];
    for event in cancels {
        let mut page = controller_page(&paths);
        capture(&mut page, PadAction::Favorite);
        let name = format!("{event:?}");
        let _ = page.update(&paths, event);
        assert_eq!(page.capturing(), None, "{name}");
    }
    // A background answer leaves it waiting.
    let mut page = controller_page(&paths);
    capture(&mut page, PadAction::Favorite);
    let sequence = start_check(&mut page);
    let _ = page.update(
        &paths,
        Event::Checked(1, sequence, load::Texts::read_global(&paths)),
    );
    let _ = page.update(&paths, Event::Scrolled(Tab::Controller, 40.0));
    // A GOG answer that came back on its own, too.
    let _ = page.update(
        &paths,
        Event::Gog(gog::Event::StatusLoaded(1, 0, Ok(gog::Status::LoggedOut))),
    );
    assert_eq!(page.capturing(), Some(PadAction::Favorite));
    // And where a key row is, which only scrolls.
    let bounds = crate::grid_motion::CardBounds {
        card: iced::Rectangle::default(),
        viewport: iced::Rectangle::default(),
        offset: iced::Vector::ZERO,
    };
    for event in [
        Event::SteamKeyLocated(1, bounds),
        Event::SteamGridDbKeyLocated(1, bounds),
    ] {
        let name = format!("{event:?}");
        let _ = page.update(&paths, event);
        assert_eq!(page.capturing(), Some(PadAction::Favorite), "{name}");
    }
}

#[test]
fn the_holder_of_a_picked_button_takes_its_own_default_when_free() {
    let (_root, paths) = setup();
    // Favorite is left unbound, and Mark sits on RS, off its default X.
    write_library(
        &paths,
        "schema_version = 1\n\n[input.buttons]\nconfirm = \"y\"\nfavorite = \"y\"\nmark = \"rs\"\n",
    );
    let mut page = controller_page(&paths);
    assert_eq!(button(&page, PadAction::Favorite), None);
    form(&mut page).assign(PadAction::Favorite, PadButton::Rs);
    assert_eq!(button(&page, PadAction::Favorite), Some(PadButton::Rs));
    assert_eq!(button(&page, PadAction::Mark), Some(PadButton::X));
}

#[test]
fn a_hand_written_default_is_no_change_after_a_swap_back_or_reset() {
    let (_root, paths) = setup();
    // Favorite on Y is its own default, written out by hand.
    write_library(
        &paths,
        "schema_version = 1\n\n[input.buttons]\nfavorite = \"y\"\n",
    );
    let mut page = controller_page(&paths);
    assert!(!page.is_dirty());
    form(&mut page).assign(PadAction::Favorite, PadButton::A);
    assert_eq!(page.changes(), 1);
    form(&mut page).assign(PadAction::Favorite, PadButton::Y);
    assert_eq!(page.changes(), 0);
    assert!(global_editor(&page).form.library_edits().input.is_none());
    let _ = page.update(&paths, Event::ResetButtons);
    assert_eq!(page.changes(), 0);
    assert!(global_editor(&page).form.library_edits().is_empty());
}

#[test]
fn reset_keeps_keys_this_wineo_doesnt_know() {
    let (_root, paths) = setup();
    write_library(
        &paths,
        "schema_version = 1\n\n[input.buttons]\nteleport = \"a\"\nfavorite = \"rs\"\n",
    );
    let mut page = controller_page(&paths);
    let _ = page.update(&paths, Event::ResetButtons);
    assert_eq!(page.changes(), 1);
    assert!(save(&paths, &page).failed.is_none());
    assert_eq!(
        fs::read_to_string(paths.library_file()).unwrap(),
        "schema_version = 1\n\n[input.buttons]\nteleport = \"a\"\n"
    );
}

mod app {
    //! The capture in the app: pad presses go to the waiting row first.

    use iced::keyboard::{Key, Modifiers, key::Named};
    use iced::window;

    use super::*;
    use crate::Message;
    use crate::pad::{PadEvent, PadId, PadInfo, Raw};

    fn xbox() -> PadInfo {
        PadInfo {
            name: "Xbox Wireless Controller".to_owned(),
            vendor: Some(0x045e),
            product: Some(0x0b13),
        }
    }

    /// Global settings open and loaded, a pad connected, the window
    /// focused, and the pad clock pinned.
    fn app_in(paths: &Paths) -> (App, Instant) {
        let mut app = App::boot(paths.clone()).0;
        let start = Instant::now();
        app.pad_clock = Some(start);
        let _ = app.update(Message::Pad(PadEvent::Connected(PadId::Gilrs(0), xbox())));
        let id = app.main_window.unwrap();
        let _ = app.update(Message::Window(id, window::Event::Focused));
        let _ = app.open_global_settings();
        let generation = app.settings.as_ref().unwrap().generation;
        let _ = app.update(Message::Settings(Event::Loaded(
            generation,
            load::snapshot_global(paths),
        )));
        let _ = app.update(Message::Settings(Event::Tab(Tab::Controller)));
        (app, start)
    }

    fn page(app: &App) -> &Page {
        app.settings.as_ref().unwrap()
    }

    fn press(app: &mut App, raw: Raw) {
        let _ = app.update(Message::Pad(PadEvent::Pressed(PadId::Gilrs(0), raw)));
        let _ = app.update(Message::Pad(PadEvent::Released(PadId::Gilrs(0), raw)));
    }

    fn start_capture(app: &mut App, action: PadAction) {
        let _ = app.update(Message::Settings(Event::CaptureButton(action)));
        assert_eq!(page(app).capturing(), Some(action));
    }

    #[test]
    fn the_next_pad_button_goes_to_the_waiting_row_b_included() {
        let (_root, paths) = setup();
        let (mut app, _) = app_in(&paths);
        start_capture(&mut app, PadAction::Favorite);
        // A D-pad press isn't a button, so it keeps waiting.
        press(&mut app, Raw::DPadLeft);
        assert_eq!(page(&app).capturing(), Some(PadAction::Favorite));
        press(&mut app, Raw::West);
        assert_eq!(page(&app).capturing(), None);
        assert_eq!(button(page(&app), PadAction::Favorite), Some(PadButton::X));
        assert_eq!(button(page(&app), PadAction::Mark), Some(PadButton::Y));

        // B is taken for the row too, rather than going back.
        start_capture(&mut app, PadAction::Confirm);
        press(&mut app, Raw::East);
        assert_eq!(button(page(&app), PadAction::Confirm), Some(PadButton::B));
        assert_eq!(button(page(&app), PadAction::Back), Some(PadButton::A));
        assert!(app.settings.is_some());

        // Start too, which doesn't also toggle full screen.
        start_capture(&mut app, PadAction::Random);
        press(&mut app, Raw::Start);
        assert_eq!(
            button(page(&app), PadAction::Random),
            Some(PadButton::Start)
        );
        assert_eq!(app.fullscreen, crate::fullscreen::Owner::Nobody);
        // With nothing waiting, Start does what the saved map says, since
        // the page's picks are only a draft until saved.
        press(&mut app, Raw::Start);
        assert_eq!(app.fullscreen, crate::fullscreen::Owner::User);
    }

    #[test]
    fn with_the_switch_saved_off_the_drafts_switch_starts_the_reader_and_the_rows() {
        let (_root, paths) = setup();
        write_library(
            &paths,
            "schema_version = 1\n\n[input]\ncontroller = false\n",
        );
        let (mut app, _) = app_in(&paths);
        assert!(!app.input.controller);
        assert!(!app.pad_reading, "off at start, the reader waits");
        // Off in the draft too: the rows don't wait for a pad.
        let _ = app.update(Message::Settings(Event::CaptureButton(PadAction::Favorite)));
        assert_eq!(page(&app).capturing(), None);

        // On in the draft, before any save.
        let _ = app.update(Message::Settings(Event::GlobalController(true)));
        assert!(app.pad_reading);
        assert!(!app.input.controller, "the saved switch is still off");
        start_capture(&mut app, PadAction::Favorite);
        press(&mut app, Raw::West);
        assert_eq!(page(&app).capturing(), None);
        assert_eq!(button(page(&app), PadAction::Favorite), Some(PadButton::X));

        // Off in the draft again: the reader stays, the rows stop.
        let _ = app.update(Message::Settings(Event::GlobalController(false)));
        assert!(app.pad_reading);
        let _ = app.update(Message::Settings(Event::CaptureButton(PadAction::Mark)));
        assert_eq!(page(&app).capturing(), None);
    }

    #[test]
    fn a_waiting_row_hears_no_pad_until_the_gate_opens() {
        let (_root, paths) = setup();
        let (mut app, _) = app_in(&paths);
        // As at launch: no real focus or press yet.
        app.pad_gate = crate::app_pad::Gate::default();
        assert!(!app.pad_gate_open());
        start_capture(&mut app, PadAction::Favorite);
        press(&mut app, Raw::West);
        assert_eq!(page(&app).capturing(), Some(PadAction::Favorite));
        assert_eq!(button(page(&app), PadAction::Favorite), Some(PadButton::Y));
    }

    #[test]
    fn the_rows_open_in_the_connected_pads_labels() {
        let (_root, paths) = setup();
        let mut app = App::boot(paths.clone()).0;
        let dualsense = PadInfo {
            name: "DualSense Wireless Controller".to_owned(),
            vendor: Some(0x054c),
            product: Some(0x0ce6),
        };
        let _ = app.update(Message::Pad(PadEvent::Connected(
            PadId::Gilrs(0),
            dualsense,
        )));
        let _ = app.open_global_settings();
        assert_eq!(page(&app).pad_style, crate::pad::Style::PlayStation);
        let generation = page(&app).generation;
        let _ = app.update(Message::Settings(Event::Loaded(
            generation,
            load::snapshot_global(&paths),
        )));
        let _ = app.update(Message::Settings(Event::Tab(Tab::Controller)));
        let texts = page_texts(page(&app), &paths);
        assert!(texts.iter().any(|text| text == "L1"), "{texts:?}");
        assert!(!texts.iter().any(|text| text == "LB"));
    }

    #[test]
    fn the_wait_gives_up_after_five_seconds_on_the_pad_clock() {
        let (_root, paths) = setup();
        let (mut app, start) = app_in(&paths);
        start_capture(&mut app, PadAction::Favorite);
        assert_eq!(app.capture_wake.due(), Some(start + CAPTURE_FOR));
        app.pad_clock = Some(start + CAPTURE_FOR - Duration::from_millis(1));
        let generation = app.capture_wake.generation();
        let _ = app.update(Message::CaptureTimeout(generation));
        // Early, it re-arms and keeps waiting.
        assert_eq!(page(&app).capturing(), Some(PadAction::Favorite));
        app.pad_clock = Some(start + CAPTURE_FOR);
        let generation = app.capture_wake.generation();
        let _ = app.update(Message::CaptureTimeout(generation));
        assert_eq!(page(&app).capturing(), None);
        assert_eq!(app.capture_wake.due(), None);
        press(&mut app, Raw::West);
        assert!(!page(&app).is_dirty());
    }

    #[test]
    fn esc_losing_focus_or_the_pad_leaving_ends_the_wait() {
        let (_root, paths) = setup();
        let (mut app, _) = app_in(&paths);
        start_capture(&mut app, PadAction::Favorite);
        let _ = app.update(Message::Key(
            Key::Named(Named::Escape),
            Modifiers::empty(),
            iced::event::Status::Ignored,
        ));
        assert_eq!(page(&app).capturing(), None);

        start_capture(&mut app, PadAction::Favorite);
        let id = app.main_window.unwrap();
        let _ = app.update(Message::Window(id, window::Event::Unfocused));
        assert_eq!(page(&app).capturing(), None);
        let _ = app.update(Message::Window(id, window::Event::Focused));

        start_capture(&mut app, PadAction::Favorite);
        let _ = app.update(Message::Pad(PadEvent::Disconnected(PadId::Gilrs(0))));
        assert_eq!(page(&app).capturing(), None);
        assert!(!page(&app).is_dirty());
    }

    fn key(named: Named) -> iced::Event {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: Key::Named(named),
            modified_key: Key::Named(named),
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: iced::keyboard::Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        })
    }

    fn mouse(button: iced::mouse::Button) -> iced::Event {
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(button))
    }

    /// The window's `Pressed` for `event`, which any key or mouse button
    /// gives, whatever is under the pointer.
    fn pressed(app: &App, event: iced::Event) -> Message {
        let id = app.main_window.unwrap();
        let pressed = crate::window_or_press(event.clone(), id);
        assert!(matches!(pressed, Some(Message::Pressed)), "{event:?}");
        pressed.unwrap()
    }

    fn at(app: &mut App, start: Instant, after: Duration) {
        app.pad_clock = Some(start + after);
    }

    #[test]
    fn any_click_or_key_after_the_starting_one_ends_the_wait() {
        use crate::app_pad::PRESS_GRACE;
        let (_root, paths) = setup();
        let (mut app, start) = app_in(&paths);
        // A click: the button takes it on release, so its press comes
        // first, while nothing waits yet, and the row's message after.
        for (round, button) in [iced::mouse::Button::Left, iced::mouse::Button::Right]
            .into_iter()
            .enumerate()
        {
            let start = start + Duration::from_secs(10 * round as u64);
            at(&mut app, start, Duration::ZERO);
            let _ = app.update(pressed(&app, mouse(button)));
            start_capture(&mut app, PadAction::Favorite);
            // Another click anywhere (a text field, outside the column,
            // the header) after the grace ends it.
            at(&mut app, start, PRESS_GRACE);
            let _ = app.update(pressed(&app, mouse(button)));
            assert_eq!(page(&app).capturing(), None, "{button:?}");
        }
        // Enter on the row: the row takes it on the key's press, so the
        // key's `Pressed` comes after, inside the grace, and keeps it.
        let start = start + Duration::from_secs(30);
        at(&mut app, start, Duration::ZERO);
        start_capture(&mut app, PadAction::Favorite);
        let _ = app.update(pressed(&app, key(Named::Enter)));
        at(&mut app, start, PRESS_GRACE - Duration::from_millis(1));
        let _ = app.update(pressed(&app, key(Named::Tab)));
        assert_eq!(page(&app).capturing(), Some(PadAction::Favorite));
        // Any key after the grace ends it.
        at(&mut app, start, PRESS_GRACE);
        let _ = app.update(pressed(&app, key(Named::Tab)));
        assert_eq!(page(&app).capturing(), None);
        // A tab switch too.
        at(&mut app, start, Duration::from_secs(2));
        start_capture(&mut app, PadAction::Favorite);
        let _ = app.update(Message::Settings(Event::Tab(Tab::Appearance)));
        assert_eq!(page(&app).capturing(), None);
    }

    #[test]
    fn a_click_on_the_waiting_row_stops_the_wait() {
        use crate::app_pad::{CLICK_STOP, PRESS_GRACE};
        let (_root, paths) = setup();
        let (mut app, start) = app_in(&paths);
        start_capture(&mut app, PadAction::Favorite);
        // The click's press, then its release's message for the same row.
        at(&mut app, start, PRESS_GRACE);
        let _ = app.update(pressed(&app, mouse(iced::mouse::Button::Left)));
        at(&mut app, start, PRESS_GRACE + Duration::from_millis(120));
        let _ = app.update(Message::Settings(Event::CaptureButton(PadAction::Favorite)));
        assert_eq!(page(&app).capturing(), None);

        // A click on another row moves the wait there.
        let (mut app, start) = app_in(&paths);
        start_capture(&mut app, PadAction::Favorite);
        at(&mut app, start, PRESS_GRACE);
        let _ = app.update(pressed(&app, mouse(iced::mouse::Button::Left)));
        let _ = app.update(Message::Settings(Event::CaptureButton(PadAction::Mark)));
        assert_eq!(page(&app).capturing(), Some(PadAction::Mark));

        // A press elsewhere ends it, and a fresh click on the same row right
        // after, its own press first, starts it again.
        let (mut app, start) = app_in(&paths);
        start_capture(&mut app, PadAction::Favorite);
        at(&mut app, start, PRESS_GRACE);
        let _ = app.update(pressed(&app, mouse(iced::mouse::Button::Left)));
        assert_eq!(page(&app).capturing(), None);
        at(&mut app, start, PRESS_GRACE + Duration::from_millis(100));
        let _ = app.update(pressed(&app, mouse(iced::mouse::Button::Left)));
        let _ = app.update(Message::Settings(Event::CaptureButton(PadAction::Favorite)));
        assert_eq!(page(&app).capturing(), Some(PadAction::Favorite));

        // A press elsewhere ends it, and a later message for the same row,
        // past the click window, starts it again.
        let (mut app, start) = app_in(&paths);
        start_capture(&mut app, PadAction::Favorite);
        at(&mut app, start, PRESS_GRACE);
        let _ = app.update(pressed(&app, mouse(iced::mouse::Button::Left)));
        assert_eq!(page(&app).capturing(), None);
        at(&mut app, start, PRESS_GRACE + CLICK_STOP);
        let _ = app.update(Message::Settings(Event::CaptureButton(PadAction::Favorite)));
        assert_eq!(page(&app).capturing(), Some(PadAction::Favorite));

        // Enter on the waiting row: its message first stops it, and the
        // key's press after does nothing more.
        let (mut app, start) = app_in(&paths);
        start_capture(&mut app, PadAction::Favorite);
        at(&mut app, start, PRESS_GRACE + Duration::from_secs(1));
        let _ = app.update(Message::Settings(Event::CaptureButton(PadAction::Favorite)));
        assert_eq!(page(&app).capturing(), None);
        let _ = app.update(pressed(&app, key(Named::Enter)));
        assert_eq!(page(&app).capturing(), None);
        // And the next Enter starts it again.
        let _ = app.update(Message::Settings(Event::CaptureButton(PadAction::Favorite)));
        assert_eq!(page(&app).capturing(), Some(PadAction::Favorite));
    }

    #[test]
    fn a_saved_remap_reaches_the_live_map_and_the_pads_style_the_rows() {
        let (_root, paths) = setup();
        let (mut app, _) = app_in(&paths);
        assert_eq!(
            app.input.bindings().action(PadButton::X),
            Some(PadAction::Mark)
        );
        // Another window, or this page's save, writes a remap.
        write_library(
            &paths,
            "schema_version = 1\n\n[input.buttons]\nconfirm = \"x\"\nmark = \"a\"\n",
        );
        // The page's next check finds it and rebases, as it would live.
        let generation = page(&app).generation;
        let sequence = start_check(app.settings.as_mut().unwrap());
        let _ = app.update(Message::Settings(Event::Checked(
            generation,
            sequence,
            load::Texts::read_global(&paths),
        )));
        assert!(page(&app).loading());
        let _ = app.update(Message::Settings(Event::Loaded(
            generation,
            load::snapshot_global(&paths),
        )));
        assert_eq!(
            app.input.bindings().action(PadButton::X),
            Some(PadAction::Confirm)
        );
        assert_eq!(
            app.input.bindings().action(PadButton::A),
            Some(PadAction::Mark)
        );

        // A pad press styles the rows in its own labels.
        let nintendo = PadInfo {
            name: "Nintendo Switch Pro Controller".to_owned(),
            vendor: Some(0x057e),
            product: Some(0x2009),
        };
        let _ = app.update(Message::Pad(PadEvent::Connected(PadId::Gilrs(1), nintendo)));
        assert_eq!(page(&app).pad_style, crate::pad::Style::Xbox);
        let _ = app.update(Message::Pad(PadEvent::Pressed(
            PadId::Gilrs(1),
            Raw::LeftBumper,
        )));
        assert_eq!(page(&app).pad_style, crate::pad::Style::Nintendo);
    }

    #[test]
    fn a_waiting_row_takes_a_c_stick_push_with_the_adapter_on_in_the_draft() {
        use crate::pad::adapter::{Report, State, port_info};
        let (_root, paths) = setup();
        let (mut app, _) = app_in(&paths);
        let port = PadId::Adapter(0);
        let adapter = |app: &mut App, report| {
            let _ = app.update(Message::Adapter(report));
        };
        // Saved off: what an old reader sends is dropped.
        assert!(!app.adapter_subscribed());
        adapter(
            &mut app,
            Report::Pad(PadEvent::Connected(port, port_info(0))),
        );
        assert_eq!(page(&app).pads, ["Xbox Wireless Controller"]);

        // On in the draft, before any save.
        let _ = app.update(Message::Settings(Event::GlobalGamecubeAdapter(true)));
        assert!(app.adapter_subscribed() && app.adapter_wanted());
        assert!(!app.input.gamecube_adapter, "the saved switch is still off");
        adapter(&mut app, Report::State(State::Held));
        adapter(
            &mut app,
            Report::Pad(PadEvent::Connected(port, port_info(0))),
        );
        assert_eq!(
            page(&app).pads,
            ["Xbox Wireless Controller", "GameCube controller (port 1)"]
        );
        start_capture(&mut app, PadAction::Random);
        adapter(
            &mut app,
            Report::Pad(PadEvent::Pressed(port, Raw::LeftTrigger)),
        );
        assert_eq!(page(&app).capturing(), None);
        assert_eq!(button(page(&app), PadAction::Random), Some(PadButton::Lt));
        // The rows now read in its words.
        assert_eq!(page(&app).pad_style, crate::pad::Style::GameCube);

        // Off in the draft again: the reader and its pads go.
        let _ = app.update(Message::Settings(Event::GlobalGamecubeAdapter(false)));
        assert!(!app.adapter_subscribed());
        assert_eq!(page(&app).pads, ["Xbox Wireless Controller"]);
        assert_eq!(page(&app).adapter, State::Absent);
    }

    #[test]
    fn with_the_controller_switch_saved_off_the_drafts_switch_starts_the_adapters_reader() {
        let (_root, paths) = setup();
        write_library(
            &paths,
            "schema_version = 1\n\n[input]\ncontroller = false\ngamecube_adapter = true\n",
        );
        let (mut app, _) = app_in(&paths);
        assert!(app.input.gamecube_adapter && !app.input.controller);
        assert!(!app.adapter_subscribed());
        let _ = app.update(Message::Settings(Event::GlobalController(true)));
        assert!(app.adapter_subscribed() && app.adapter_wanted());
        let _ = app.update(Message::Settings(Event::GlobalController(false)));
        assert!(!app.adapter_subscribed());
    }

    #[test]
    fn one_switchs_saved_value_never_pairs_with_the_others_draft() {
        let (_root, paths) = setup();
        // Saved: controller on, adapter off. The draft turns the adapter on,
        // then the Controller off.
        write_library(
            &paths,
            "schema_version = 1\n\n[input]\ncontroller = true\ngamecube_adapter = false\n",
        );
        let (mut app, _) = app_in(&paths);
        let _ = app.update(Message::Settings(Event::GlobalGamecubeAdapter(true)));
        assert!(app.adapter_subscribed());
        let _ = app.update(Message::Settings(Event::GlobalController(false)));
        assert_eq!(page(&app).draft_gamecube_adapter(), Some(true));
        assert!(!app.adapter_subscribed() && !app.adapter_wanted());

        // The mirror: saved controller off, adapter on; the draft turns the
        // Controller on, then the adapter off.
        let (_root, paths) = setup();
        write_library(
            &paths,
            "schema_version = 1\n\n[input]\ncontroller = false\ngamecube_adapter = true\n",
        );
        let (mut app, _) = app_in(&paths);
        let _ = app.update(Message::Settings(Event::GlobalController(true)));
        assert!(app.adapter_subscribed());
        let _ = app.update(Message::Settings(Event::GlobalGamecubeAdapter(false)));
        assert_eq!(page(&app).draft_controller(), Some(true));
        assert!(!app.adapter_subscribed() && !app.adapter_wanted());
    }

    /// Runs a save the way the worker does and lands it and the reload after.
    fn save_app(app: &mut App, paths: &Paths) {
        let _ = app.update(Message::Settings(Event::Save));
        assert!(page(app).saving, "Save started");
        let report = super::save(paths, page(app));
        let generation = page(app).generation;
        let _ = app.update(Message::Settings(Event::Saved(generation, Ok(report))));
        let _ = app.update(Message::Settings(Event::Loaded(
            generation,
            load::snapshot_global(paths),
        )));
    }

    #[test]
    fn a_bar_showing_when_the_hint_switch_is_saved_off_is_gone_when_settings_closes() {
        let (_root, paths) = setup();
        let (mut app, _) = app_in(&paths);
        // A press showed the bar before Settings opened over it.
        app.pad_hint = Some(crate::pad::Style::Xbox);
        let _ = app.update(Message::Settings(Event::GlobalHintBar(false)));
        assert!(app.input.hint_bar, "only the saved value counts");
        assert!(app.pad_hint.is_some());
        save_app(&mut app, &paths);
        assert!(!app.input.hint_bar);
        assert!(app.pad_hint.is_none());

        app.settings = None;
        assert!(app.pad_hint_view().is_none());
        assert_eq!(app.bar_room(), 0.0);
    }

    #[test]
    fn a_hint_switch_off_in_the_draft_alone_leaves_the_bar_as_it_is() {
        let (_root, paths) = setup();
        let (mut app, _) = app_in(&paths);
        app.pad_hint = Some(crate::pad::Style::Xbox);
        let _ = app.update(Message::Settings(Event::GlobalHintBar(false)));
        app.settings = None;
        assert!(app.pad_hint_view().is_some());
    }

    #[test]
    fn both_saved_on_holds_until_a_draft_with_one_off_is_saved() {
        for adapter_off in [true, false] {
            let (_root, paths) = setup();
            write_library(
                &paths,
                "schema_version = 1\n\n[input]\ncontroller = true\ngamecube_adapter = true\n",
            );
            let (mut app, _) = app_in(&paths);
            assert!(app.adapter_wanted() && *app.adapter.link().wanted.borrow());
            let event = if adapter_off {
                Event::GlobalGamecubeAdapter(false)
            } else {
                Event::GlobalController(false)
            };
            let _ = app.update(Message::Settings(event));
            assert!(app.adapter_wanted(), "adapter off: {adapter_off}");
            assert!(*app.adapter.link().wanted.borrow());
            save_app(&mut app, &paths);
            assert!(!page(&app).is_dirty());
            assert_eq!(app.input.gamecube_adapter, !adapter_off);
            assert_eq!(app.input.controller, adapter_off);
            assert!(!app.adapter_subscribed(), "adapter off: {adapter_off}");
            assert!(!*app.adapter.link().wanted.borrow());
        }
    }
}

#[test]
fn a_locked_rows_glyph_is_dimmed() {
    let (_root, paths) = setup();
    let mut page = controller_page(&paths);
    page.pad_style = crate::pad::Style::GameCube;
    // The GameCube A's green, which only Confirm's row shows, and Z's
    // purple pill, which only Layout's does.
    let green = [0x16, 0xa4, 0x88];
    let purple = [0x6a, 0x55, 0xc8];
    let shown = |page: &Page| {
        let pixels = crate::layout_probe::render(
            &mut page.view(&paths, crate::theme::Palette::DARK),
            iced::Size::new(900.0, 3000.0),
        );
        [green, purple].map(|color| {
            pixels.chunks(4).any(|pixel| {
                pixel[3] == 255
                    && pixel[..3]
                        .iter()
                        .zip(color)
                        .all(|(found, wanted)| found.abs_diff(wanted) <= 3)
            })
        })
    };
    assert_eq!(shown(&page), [true, true], "full strength while unlocked");
    let _ = page.update(&paths, Event::GlobalController(false));
    assert_eq!(shown(&page), [false, false], "dimmed while locked");
}

/// Under the pseudo-locale the Controller tab shows only catalog text and
/// the buttons' own labels, while capturing a button and after a swap.
#[test]
fn the_remap_rows_are_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    use crate::theme::Palette;
    wineo_l10n::with_language("en-x-pseudo", || {
        let (_root, paths) = setup();
        let mut page = controller_page(&paths);
        let size = iced::Size::new(900.0, 2000.0);
        let mut sweep = Sweep::default();
        capture(&mut page, PadAction::Favorite);
        let buttons = crate::pad::glyph::every_label();
        sweep.look(
            "capturing",
            page.view(&paths, Palette::DARK),
            size,
            &buttons,
        );
        assert!(page.take_capture(PadButton::A));
        sweep.look(
            "after a swap",
            page.view(&paths, Palette::DARK),
            size,
            &buttons,
        );
        sweep.done();
    });
}
