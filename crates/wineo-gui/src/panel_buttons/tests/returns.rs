//! What closes a page or menu a panel button opened, and what the next
//! press then does.

use super::*;

/// A way to close what's open.
#[derive(Debug, Clone, Copy)]
enum Close {
    Back,
    Escape,
    CtrlEnter,
    /// Enter, Space, and a click on the control of that id.
    Control(&'static str),
    /// A click on a button only a mouse can press.
    Click(&'static str),
}

type Open = fn(&mut Window);

/// What a panel button opens, the button, and what closes it besides Back
/// and Esc. A press on the button opens it, then `on` goes further in.
struct Opened {
    name: &'static str,
    before: Open,
    spot: Spot,
    on: Open,
    closes: &'static [Close],
}

fn with_config(window: &mut Window) {
    let config = window.app.paths.environment_config("alpha");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(config, "schema_version = 1\nkind = 'native'\n").unwrap();
}

/// With everything Wine games have in the Actions menu.
fn wine_game(window: &mut Window) {
    let prefix = std::path::PathBuf::from("/games/alpha-prefix");
    window.edit(|card| {
        card.kind = Some(CardKind::Wine);
        card.prefix = Some(prefix.clone());
    });
}

fn fixing(window: &mut Window) {
    let scope = Scope::Environment("alpha".into());
    window.app.change = Some(checkup::Change::for_test(scope, true));
}

fn gog_game(window: &mut Window) {
    window.edit(|card| {
        card.kind = Some(CardKind::Wine);
        card.gog = gog(false);
    });
}

/// The plan a store's Finish waits for came back, with the number of its
/// request, so Back works.
fn planned(window: &mut Window, event: impl Fn(u64) -> crate::flow::Event) {
    for number in 0..4 {
        window.send(Message::Flow(window.app.flow_generation, event(number)));
    }
    assert!(!window.app.flow.as_ref().expect("the page").busy());
}

fn row(window: &mut Window, id: &'static str) {
    window.run(iced::widget::operation::focus(Id::new(id)));
    window.confirm();
    assert!(window.app.action_menu.is_none(), "{id}");
}

fn opened() -> Vec<Opened> {
    use Close::{Click, Control, CtrlEnter};
    let none: Open = |_| ();
    let actions = |name, on, closes| Opened {
        name,
        before: none,
        spot: Spot::Actions,
        on,
        closes,
    };
    let from = |name, before, spot, closes| Opened {
        name,
        before,
        spot,
        on: none,
        closes,
    };
    vec![
        from(
            "Settings",
            none,
            Spot::Settings,
            &[Control("settings-back")],
        ),
        from("Art", with_config, Spot::Art, &[Click("Back")]),
        from(
            "Notes",
            none,
            Spot::Notes,
            // Nothing changed, so Save only closes.
            &[
                CtrlEnter,
                Control(crate::notes_dialog::CANCEL_ID),
                Control(crate::notes_dialog::SAVE_ID),
            ],
        ),
        from("Version", gog_game, Spot::Version, &[Click("Back")]),
        Opened {
            on: |window| {
                planned(window, |number| {
                    let failed = Err("It broke.".into());
                    crate::flow::gog_update::Event::Planned(number, failed).into()
                })
            },
            ..from(
                "Finish a GOG download",
                |window| window.edit(|card| card.gog = gog(true)),
                Spot::GogFinish,
                &[Click("Back")],
            )
        },
        Opened {
            on: |window| {
                planned(window, |number| {
                    let failed = Err("It broke.".into());
                    crate::flow::epic_update::Event::Planned(number, failed).into()
                })
            },
            ..from(
                "Finish an Epic download",
                |window| {
                    let unfinished = wineo_core::epic::game::Work::Update;
                    window.edit(|card| card.epic = epic(Some(unfinished)));
                },
                Spot::EpicFinish,
                &[Click("Back to library")],
            )
        },
        from(
            "Log",
            |window| running(&mut window.app),
            Spot::Log,
            &[Click("Back")],
        ),
        from(
            "Progress",
            |window| {
                window.edit(|card| card.progress = Some(wineo_core::library::Progress::Playing));
            },
            Spot::Progress,
            &[Control("panel-progress-row:playing")],
        ),
        from(
            "The after hook's question",
            |window| over::after_hook(&mut window.app),
            Spot::Stop,
            &[
                Control(panel::HOOK_CANCEL_ID),
                Control(panel::HOOK_CONFIRM_ID),
            ],
        ),
        actions(
            "Actions",
            none,
            &[
                Control("action-menu-favorite"),
                Control("action-menu-close"),
            ],
        ),
        actions(
            "Settings from Actions",
            |window| row(window, "action-menu-settings"),
            &[Control("settings-back")],
        ),
        actions(
            "Remove",
            |window| row(window, "action-menu-remove"),
            &[Control("remove-cancel")],
        ),
        actions(
            "Checkup",
            |window| row(window, "action-menu-check"),
            &[Control("checkup-environment-alpha-back")],
        ),
        actions("Clone", |window| row(window, "action-menu-clone"), &[]),
        from("The install log", fixing, Spot::CheckLog, &[Click("Back")]),
        actions(
            "Copy to portable",
            |window| row(window, "action-menu-copy"),
            &[Click("Back")],
        ),
        Opened {
            before: with_config,
            ..actions(
                "Art from Actions",
                |window| row(window, "action-menu-art"),
                &[Click("Back")],
            )
        },
        Opened {
            before: gog_game,
            ..actions(
                "Version from Actions",
                |window| row(window, "action-menu-version"),
                &[Click("Back")],
            )
        },
        Opened {
            before: wine_game,
            ..actions(
                "Snapshots",
                |window| row(window, "action-menu-snapshots"),
                &[Click("Back")],
            )
        },
        Opened {
            before: wine_game,
            ..actions(
                "Run a program",
                |window| row(window, "action-menu-run"),
                &[Click("Back")],
            )
        },
        Opened {
            before: wine_game,
            ..actions(
                "Winetricks",
                |window| row(window, "action-menu-winetricks"),
                &[Click("Back")],
            )
        },
    ]
}

impl Opened {
    fn open(&self) -> Window {
        let mut window = window();
        (self.before)(&mut window);
        window.go(self.spot);
        window.confirm();
        (self.on)(&mut window);
        assert!(window.app.library_covered(), "{}", self.name);
        window
    }

    /// Closed by a key or the controller, the highlight is on the button
    /// that opened it, and only that one is pressed next.
    fn returns(&self, mut window: Window, how: &str) {
        let name = format!("{} closed by {how}", self.name);
        assert!(!window.app.library_covered(), "{name}: still open");
        assert_eq!(window.at(), Some(self.spot), "{name}");
        assert!(window.idle() && window.app.marked.is_empty(), "{name}");
        window.confirm();
        (self.on)(&mut window);
        assert!(window.app.library_covered(), "{name}: A");
        window.tap(Raw::East);
        assert_eq!(window.at(), Some(self.spot), "{name}: Back");
        window.key(Named::Enter);
        assert!(window.app.library_covered(), "{name}: Enter");
        assert!(window.app.operation.is_none() && window.app.steam_request.is_none());
    }

    /// Closed with the mouse, a press is the library's again.
    fn leaves(&self, mut window: Window, how: &str) {
        let name = format!("{} closed by {how}", self.name);
        assert!(!window.app.library_covered(), "{name}: still open");
        assert!(window.app.on_panel.is_none(), "{name}");
        let plays = window
            .app
            .panel_buttons(window.app.panel_card().unwrap())
            .iter()
            .any(|button| button.spot == Spot::Play && button.enabled);
        window.confirm();
        assert!(!window.app.library_covered(), "{name}: A opens it");
        assert_eq!(window.app.operation.is_some(), plays, "{name}: A");
    }
}

/// Focuses the control `id` the way Tab gets there.
fn tab_to(window: &mut Window, id: &'static str) {
    window.run(iced::widget::operation::focus(Id::new(id)));
    assert_eq!(window.focused(), [Id::new(id)]);
}

/// Every way each of these closes, and what's pressed next. They're split
/// up because each window takes a while to lay out.
fn check(names: &[&str]) {
    let pages = opened()
        .into_iter()
        .filter(|opened| names.contains(&opened.name));
    let mut found = 0;
    for opened in pages {
        found += 1;
        for close in [Close::Back, Close::Escape].iter().chain(opened.closes) {
            let how = format!("{close:?}");
            match *close {
                Close::Back => {
                    let mut window = opened.open();
                    window.tap(Raw::East);
                    opened.returns(window, &how);
                }
                Close::Escape => {
                    let mut window = opened.open();
                    window.key(Named::Escape);
                    opened.returns(window, &how);
                }
                Close::CtrlEnter => {
                    let mut window = opened.open();
                    window.key_with(Key::Named(Named::Enter), Modifiers::COMMAND);
                    opened.returns(window, &how);
                }
                Close::Control(id) => {
                    for key in [Named::Enter, Named::Space] {
                        let mut window = opened.open();
                        tab_to(&mut window, id);
                        window.key(key);
                        opened.returns(window, &format!("{key:?} on {id}"));
                    }
                    let mut window = opened.open();
                    let place = window.laid(|laid| overlay_or_window(laid, id));
                    window.click_at(place.center());
                    opened.leaves(window, &format!("a click on {id}"));
                }
                Close::Click(label) => {
                    let mut window = opened.open();
                    let size = window.app.window_size;
                    let place = crate::layout_probe::shown(window.app.view(), size)
                        .into_iter()
                        .filter(|shown| shown.text == label)
                        // The hint bar says it too, under everything.
                        .min_by(|one, other| one.bounds.y.total_cmp(&other.bounds.y))
                        .expect(label)
                        .bounds;
                    window.click_at(place.center());
                    opened.leaves(window, &how);
                }
            }
        }
    }
    assert_eq!(found, names.len());
}

#[test]
fn pages_give_the_highlight_back_unless_the_mouse_closed_them() {
    check(&["Settings", "Art", "Version", "Clone"]);
}

#[test]
fn what_actions_opens_gives_the_highlight_back_unless_the_mouse_closed_it() {
    check(&[
        "Copy to portable",
        "Art from Actions",
        "Version from Actions",
    ]);
}

#[test]
fn a_wine_games_pages_give_the_highlight_back_unless_the_mouse_closed_them() {
    check(&["Snapshots", "Run a program", "Winetricks"]);
}

#[test]
fn notes_and_questions_give_the_highlight_back_unless_the_mouse_closed_them() {
    check(&["Notes", "Remove", "The after hook's question"]);
}

#[test]
fn menus_give_the_highlight_back_unless_the_mouse_closed_them() {
    check(&["Progress", "Actions", "Settings from Actions"]);
}

#[test]
fn logs_and_downloads_give_the_highlight_back_unless_the_mouse_closed_them() {
    check(&[
        "Log",
        "The install log",
        "Checkup",
        "Finish a GOG download",
        "Finish an Epic download",
    ]);
}

/// Notes closes once its save is done, which goes by what asked for it.
#[test]
fn a_save_closes_like_what_asked_for_it() {
    let notes = Opened {
        name: "Notes",
        before: |_| (),
        spot: Spot::Notes,
        on: |_| (),
        closes: &[],
    };
    let change = |window: &mut Window| {
        use iced::widget::text_editor::{Action, Edit};
        let edit = Action::Edit(Edit::Insert('n'));
        window.send(Message::Notes(crate::notes_dialog::Event::Edit(edit)));
    };
    let saved = |window: &mut Window| {
        assert!(window.app.notes_saving());
        let number = window.app.notes_generation;
        let set = Ok(wineo_core::library::NotesSaved::Set(true));
        window.send(Message::Notes(crate::notes_dialog::Event::Saved(
            number, set,
        )));
    };
    let mut window = notes.open();
    change(&mut window);
    window.key_with(Key::Named(Named::Enter), Modifiers::COMMAND);
    saved(&mut window);
    notes.returns(window, "Ctrl+Enter and a save");

    let save = Id::new(crate::notes_dialog::SAVE_ID);
    let mut window = notes.open();
    change(&mut window);
    window.click(save.clone());
    saved(&mut window);
    // The keyboard goes on from its button, as it does without a controller.
    assert_eq!(
        window.focused(),
        [Id::new(crate::notes_dialog::PANEL_BUTTON_ID)]
    );
    notes.leaves(window, "a click on Save");

    // The save failed, and a key closes it after all.
    let mut window = notes.open();
    change(&mut window);
    window.click(save);
    let number = window.app.notes_generation;
    let failed = Err("It broke.".into());
    window.send(Message::Notes(crate::notes_dialog::Event::Saved(
        number, failed,
    )));
    window.tap(Raw::East);
    tab_to(&mut window, crate::notes_dialog::DISCARD_ID);
    window.key(Named::Enter);
    notes.returns(window, "a key after a failed save");
}

/// A button's focus from Tab or a click is gone once the highlight is back.
#[test]
fn what_was_focused_under_a_page_has_no_ring_beside_the_highlight() {
    let mut window = window();
    running(&mut window.app);
    window.go(Spot::Log);
    window.confirm();
    tab_to(&mut window, "library-sort");
    window.tap(Raw::East);
    assert_eq!(window.at(), Some(Spot::Log));
    assert_eq!(window.focused(), []);
}

/// Where the control `id` is, in a menu over the window or in it.
fn overlay_or_window(laid: &mut Laid<'_, Message>, id: &'static str) -> Rectangle {
    let found = Arc::new(Mutex::new(None));
    let sink = found.clone();
    laid.run_everywhere(Box::new(iced::advanced::widget::operation::map(
        crate::library_menu::bounds_of(Id::new(id)),
        move |bounds| {
            if let Some(bounds) = bounds {
                *sink.lock().unwrap() = Some(bounds);
            }
        },
    )));
    let place = *found.lock().unwrap();
    place.expect(id)
}
