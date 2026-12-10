//! The pseudo sweep over the whole window: each page and the library's
//! states, built and shown under `en-x-pseudo`, show only bracketed text
//! besides what the fixture supplied. Flows and dialogs with steps of their
//! own are swept beside their other tests, from their own fixtures.

use std::fs;
use std::time::{Duration, Instant};

use wineo_core::library::{GroupBy, ViewLayout};
use wineo_core::runtime::State;
use wineo_l10n::with_language;

use super::sweep::{LIBRARY, Sweep};
use crate::sidebar::Section;
use crate::{App, Message};

const PSEUDO: &str = "en-x-pseudo";

/// Sweeps the whole window as it is now.
trait Window {
    fn window(&mut self, place: &str, app: &App, data: &[&str]);
}

impl Window for Sweep {
    fn window(&mut self, place: &str, app: &App, data: &[&str]) {
        self.look(place, app.view(), app.window_size, data);
    }
}

fn loaded() -> App {
    let mut app = crate::tests::app();
    let _ = app.update(Message::Loaded(Ok(super::sweep::library())));
    app
}

fn native(app: &App, name: &str) {
    let config = app.paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, "schema_version = 1\nkind = 'native'\n").unwrap();
}

#[test]
fn an_empty_library_is_all_from_catalogs() {
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        let mut app = crate::tests::app();
        sweep.window("a library still loading", &app, &[]);
        let _ = app.update(Message::Loaded(Ok(Vec::new())));
        sweep.window("an empty library", &app, &[]);
        let _ = app.update(Message::Loaded(Err("broken".into())));
        sweep.window("a library that failed to load", &app, &["broken"]);
        sweep.done();
    });
}

#[test]
fn the_library_in_each_layout_and_grouping_is_all_from_catalogs() {
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        for layout in [ViewLayout::Grid, ViewLayout::List, ViewLayout::Coverflow] {
            let mut app = loaded();
            app.layout = layout;
            app.reorder();
            sweep.window(&format!("the library as {layout:?}"), &app, LIBRARY);
            let _ = app.update(Message::OpenCard("hades".into()));
            let generation = app.panel_motion.generation();
            let _ = app.update(Message::PanelTick(
                generation,
                Instant::now() + Duration::from_secs(1),
            ));
            sweep.window(&format!("the panel over {layout:?}"), &app, LIBRARY);
        }
        for group in [
            GroupBy::Tag,
            GroupBy::Source,
            GroupBy::Progress,
            GroupBy::State,
        ] {
            let mut app = loaded();
            app.group = group;
            app.order.cards_edited();
            app.reorder();
            sweep.window(&format!("the library grouped by {group:?}"), &app, LIBRARY);
        }
        // Coverflow on a collapsed section's card, whose caption names the
        // section and counts its games.
        let mut app = loaded();
        app.layout = ViewLayout::Coverflow;
        app.group = GroupBy::Tag;
        let key = crate::slot::SectionKey::Tag("vossk".into());
        app.collapsed.insert(key.clone());
        app.order.cards_edited();
        app.reorder();
        let stop = crate::coverflow::collapsed_stop(&app.grid_places(), &key)
            .expect("the collapsed section has a card");
        app.strip.go(stop, true, None, Instant::now());
        assert!(matches!(
            app.caption_at(&app.grid_places(), app.strip.target()),
            Some(crate::coverflow_widget::Caption::Section { .. })
        ));
        sweep.window("coverflow on a collapsed section", &app, LIBRARY);
        let mut app = loaded();
        let _ = app.update(Message::SearchChanged("zyxquv".into()));
        // The empty state waits for the last card to finish leaving.
        let _ = crate::tests::settle_grid(&mut app);
        let heading = tr!("empty-no-matches");
        assert!(
            crate::layout_probe::texts(app.view(), app.window_size).contains(&heading),
            "a search that finds nothing shows its empty state"
        );
        sweep.window("a search that finds nothing", &app, &["zyxquv"]);
        sweep.done();
    });
}

#[test]
fn the_librarys_menus_and_bars_are_all_from_catalogs() {
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        let mut app = loaded();
        crate::sort_control::tests::open_sort(&mut app);
        sweep.window("the Sort menu", &app, LIBRARY);

        let mut app = loaded();
        crate::filter_control::tests::open_filters(&mut app);
        sweep.window("the Filters popup", &app, LIBRARY);

        let mut app = loaded();
        let _ = app.update(Message::Context("hades".into()));
        sweep.window("a game's action menu", &app, LIBRARY);

        let mut app = loaded();
        app.toggle_mark("hades");
        app.toggle_mark("balatro");
        sweep.window("the marks bar", &app, LIBRARY);

        // Big enough that the toolbar folds its controls into More.
        let (_root, mut app) = crate::more_menu::tests::library(200);
        let mut window = crate::more_menu::tests::Window::new(&mut app);
        window.send(
            &mut app,
            vec![Message::More(crate::more_menu::Event::ToggleMenu)],
        );
        window.frame(&mut app);
        assert!(app.more_menu_shown());
        sweep.window(
            "the More menu",
            &app,
            &["game-000", "game-001", "game-002", "game-003"],
        );
        sweep.done();
    });
}

#[test]
fn each_sidebar_page_is_all_from_catalogs() {
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        for section in [
            Section::Trash,
            Section::Checkup,
            Section::Downloads,
            Section::Snapshots,
        ] {
            let mut app = loaded();
            let _ = app.update(Message::Section(section));
            sweep.window(&format!("{section:?}, loading"), &app, LIBRARY);
        }
        let mut app = loaded();
        crate::settings::open_global_loaded(&mut app);
        crate::settings::each_tab(&mut app, |app, tab| {
            // The Stores tab's placeholders: the default games folder and
            // the default language tag.
            let mut data = [LIBRARY, &["~/Games", "en-US"]].concat();
            // The remap rows name each button as the controller prints it.
            if tab == "Controller" {
                data.extend(crate::pad::glyph::every_label());
            }
            sweep.window(&format!("Settings, {tab}"), app, &data);
        });
        sweep.done();
    });
}

#[test]
fn an_environments_pages_are_all_from_catalogs() {
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        let mut app = loaded();
        let mut card = crate::tests::card("dusk", State::Inactive, 3600);
        card.prefix = Some(app.paths.default_prefix_root().join("dusk"));
        app.cards.push(card);
        native(&app, "dusk");
        app.reorder();
        let prefix = app.paths.default_prefix_root().join("dusk");
        let prefix = prefix.display().to_string();
        let data = [LIBRARY, &["dusk", &prefix]].concat();

        crate::settings::open_loaded(&mut app, "dusk");
        crate::settings::each_tab(&mut app, |app, tab| {
            sweep.window(&format!("an environment's Settings, {tab}"), app, &data);
        });

        let mut opened = |message: Message, place: &str| {
            let mut app = loaded();
            let mut card = crate::tests::card("dusk", State::Inactive, 3600);
            card.prefix = Some(app.paths.default_prefix_root().join("dusk"));
            app.cards.push(card);
            native(&app, "dusk");
            app.reorder();
            let _ = app.update(message);
            sweep.window(place, &app, &data);
        };
        opened(Message::ContextArt("dusk".into()), "Art");
        opened(Message::SnapshotsEnvironment("dusk".into()), "Snapshots");
        opened(Message::CopyPortable("dusk".into()), "Copy to portable");
        opened(
            Message::OpenTool("dusk".into(), crate::tools_page::Kind::Exec),
            "Run a program",
        );
        opened(
            Message::OpenTool("dusk".into(), crate::tools_page::Kind::Winetricks),
            "Winetricks",
        );
        opened(Message::Remove("dusk".into()), "the removal dialog");
        opened(Message::CloneEnvironment("dusk".into()), "Clone");
        opened(Message::Add, "Add");
        sweep.done();
    });
}

#[test]
fn the_windows_dialogs_menus_banners_and_toasts_are_all_from_catalogs() {
    use iced::{Point, Rectangle, Size};
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        let bounds = Some(Rectangle::new(
            Point::new(400.0, 700.0),
            Size::new(80.0, 32.0),
        ));

        let mut app = loaded();
        app.toggle_mark("hades");
        app.toggle_mark("balatro");
        let _ = app.update(Message::Tags(crate::action_bar::Event::ToggleMenu));
        let request = app.tag_opening.pending.expect("a request for the button");
        let _ = app.update(Message::Tags(crate::action_bar::Event::OpenAbove(
            request, bounds,
        )));
        assert!(app.tag_menu_shown());
        sweep.window("the marks bar's tag menu", &app, LIBRARY);

        let mut app = loaded();
        app.toggle_mark("hades");
        let _ = app.update(Message::BulkProgress(
            crate::bulk_progress::Event::ToggleMenu,
        ));
        let request = app
            .bulk_progress_opening
            .pending
            .expect("a request for the button");
        let _ = app.update(Message::BulkProgress(
            crate::bulk_progress::Event::OpenAbove(request, bounds),
        ));
        assert!(app.bulk_progress_menu_shown());
        sweep.window("the marks bar's progress menu", &app, LIBRARY);

        let mut app = loaded();
        let _ = app.update(Message::Notes(crate::notes_dialog::Event::Open(
            "hades".into(),
        )));
        sweep.window("the notes dialog", &app, LIBRARY);

        let mut app = loaded();
        app.close_prompt = true;
        sweep.window("the close prompt", &app, LIBRARY);

        let mut app = loaded();
        app.hook_stop_confirm = Some("hades".into());
        sweep.window("stopping a hook", &app, LIBRARY);

        let mut app = loaded();
        app.flag_notice(crate::language::tr!(
            "steam-dismiss-failed",
            error = "disk full"
        ));
        sweep.window("a notice", &app, &[LIBRARY, &["disk full"]].concat());

        let mut app = loaded();
        native(&app, "gone");
        let entry = wineo_core::trash::remove(&app.paths, "gone", false).unwrap();
        app.toast = Some(crate::removal::Toast::new(entry));
        sweep.window("the undo toast", &app, &[LIBRARY, &["gone"]].concat());

        let mut app = loaded();
        app.steam_nudge.show(vec![wineo_core::steam::PendingGame {
            app_id: "2".into(),
            title: "Celeste".into(),
        }]);
        sweep.window("the Steam banner", &app, &[LIBRARY, &["Celeste"]].concat());
        sweep.done();
    });
}

#[test]
fn the_notes_dialogs_states_are_all_from_catalogs() {
    use crate::notes_dialog::{Event, Problem};
    use iced::widget::text_editor::Content;
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        // What another save stored, what was typed, and a save's failure,
        // which is core's English.
        let data = [LIBRARY, &["Zorbel krant", "Vossk qorvel", "disk full"]].concat();
        let edited = || {
            let mut app = loaded();
            let _ = app.update(Message::Notes(Event::Open("hades".into())));
            app.notes.as_mut().expect("the dialog opened").content =
                Content::with_text("Vossk qorvel");
            app
        };
        let mut app = edited();
        let _ = app.update(Message::Notes(Event::Cancel));
        assert!(app.notes.as_ref().unwrap().asking);
        sweep.window("the notes dialog, discarding", &app, &data);
        for (place, problem) in [
            (
                "changed elsewhere",
                Problem::Changed(Some("Zorbel krant".into())),
            ),
            ("cleared elsewhere", Problem::Changed(None)),
            ("gone", Problem::Gone),
            ("failed", Problem::Failed("disk full".into())),
        ] {
            let mut app = edited();
            app.notes.as_mut().unwrap().problem = Some(problem);
            sweep.window(&format!("the notes dialog, {place}"), &app, &data);
        }
        let mut app = edited();
        app.notes.as_mut().unwrap().saving = Some(1);
        sweep.window("the notes dialog, saving", &app, &data);
        let mut app = edited();
        app.notes.as_mut().unwrap().content =
            Content::with_text(&"x".repeat(wineo_core::library::NOTES_MAX_CHARS + 1));
        sweep.window("the notes dialog, too long", &app, &data);
        let mut app = edited();
        app.close_prompt = true;
        app.close_notes = true;
        sweep.window("the close prompt over unsaved notes", &app, &data);
        sweep.done();
    });
}

#[test]
fn the_close_prompt_while_work_finishes_is_all_from_catalogs() {
    use crate::{Operation, OperationKind};
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        let closing = || {
            let mut app = loaded();
            app.close_prompt = true;
            app.closing = true;
            app
        };
        let mut app = loaded();
        app.close_prompt = true;
        app.quit_after_notes = true;
        sweep.window("the close prompt, notes still saving", &app, LIBRARY);
        let app = closing();
        sweep.window("the close prompt, cleaning up", &app, LIBRARY);
        let mut app = closing();
        app.change = Some(crate::removal::Change::Restore {
            id: "entry".into(),
            name: "hades".into(),
        });
        sweep.window("the close prompt, waiting on a change", &app, LIBRARY);
        let mut app = closing();
        app.operation = Some(Operation {
            name: "hades".into(),
            kind: OperationKind::Start,
            token: Some(wineo_core::cancel::Token::new()),
            cancelled: true,
            status: tr!("status-canceling"),
            install_done: None,
            installing: false,
            after_hook: false,
        });
        sweep.window("the close prompt, a start to stop", &app, LIBRARY);
        let mut app = loaded();
        native(&app, "dusk");
        let mut card = crate::tests::card("dusk", State::Inactive, 0);
        card.prefix = Some(app.paths.default_prefix_root().join("dusk"));
        app.cards.push(card);
        app.reorder();
        let _ = app.update(Message::CopyPortable("dusk".into()));
        app.portable_pages
            .get_mut("dusk")
            .expect("the page opened")
            .set_finishing();
        app.close_prompt = true;
        app.closing = true;
        assert!(app.feature_finishing());
        let data = [LIBRARY, &["dusk"]].concat();
        sweep.window("the close prompt, a copy finishing", &app, &data);
        sweep.done();
    });
}

#[test]
fn the_import_toasts_are_all_from_catalogs() {
    use crate::tests::steam_card;
    use wineo_core::steam::AppState;
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        let mut app = loaded();
        let mut first = steam_card("dusk", AppState::Installed);
        let mut second = steam_card("yrsk", AppState::Installed);
        second.steam.as_mut().unwrap().app_id = "2".into();
        for card in [&mut first, &mut second] {
            card.tags = vec!["vossk".into()];
        }
        app.cards.extend([first, second]);
        app.reorder();
        let data = [LIBRARY, &["dusk", "yrsk", "vossk"]].concat();
        for (place, ids) in [("one game", vec!["1"]), ("two games", vec!["1", "2"])] {
            let ids: Vec<String> = ids.into_iter().map(str::to_owned).collect();
            app.import_toast.await_cards(&ids);
            let cards = app.cards.clone();
            app.import_toast.resolve(&cards);
            // It shows once the Library has been on screen.
            app.import_toast.settle(true, Instant::now());
            assert!(app.import_toast_view().is_some());
            sweep.window(&format!("the import toast, {place}"), &app, &data);
        }
        sweep.done();
    });
}

/// A card in each state the panel words differently.
fn panel_cards() -> Vec<(&'static str, crate::library::Card)> {
    use crate::tests::{card, steam_card};
    use wineo_core::steam::AppState;
    let mut cards = vec![
        ("stopped", card("dusk", State::Stopped, 3600)),
        ("running", card("dusk", State::Running, 7200)),
        ("never played", card("dusk", State::Inactive, 0)),
    ];
    let mut busy = card("dusk", State::Inactive, 0);
    busy.busy = true;
    cards.push(("busy", busy));
    let mut broken = card("dusk", State::Inactive, 0);
    broken.error = Some("invalid config".into());
    cards.push(("broken", broken));
    let mut lost = card("dusk", State::Inactive, 0);
    lost.lost = true;
    cards.push(("lost", lost));
    let mut unresolved = card("dusk", State::Inactive, 0);
    unresolved.unresolved = true;
    cards.push(("unresolved", unresolved));
    let mut unknown = card("dusk", State::Inactive, 0);
    unknown.playtime_unknown = true;
    unknown.last_played_unknown = true;
    unknown.sessions = None;
    cards.push(("playtime unknown", unknown));
    let mut marked = card("dusk", State::Stopped, 60);
    marked.favorite = true;
    marked.hidden = true;
    marked.progress = Some(wineo_core::library::Progress::Playing);
    marked.notes = Some("Saved before the boss".into());
    marked.tags = vec!["vossk".into(), "kozzop".into()];
    marked.targets = vec!["vossk".into(), "redaktor".into()];
    marked.last_played_at = Some(jiff::Timestamp::now());
    cards.push(("marked, with notes and two targets", marked));
    for state in [
        AppState::NotInstalled,
        AppState::InstallQueued,
        AppState::Installing(Some(40)),
        AppState::Updating,
        AppState::Uninstalling,
        AppState::Unavailable("/mnt/steam".into()),
        AppState::Installed,
    ] {
        cards.push(("a Steam game", steam_card("dusk", state)));
    }
    // The fixture's English tag and target, as words no catalog holds.
    for (_, card) in &mut cards {
        for word in card.tags.iter_mut().chain(&mut card.targets) {
            if word == "game" {
                *word = "vossk".into();
            }
        }
        if card.default_target.as_deref() == Some("game") {
            card.default_target = Some("vossk".into());
        }
    }
    cards
}

#[test]
fn the_panel_in_each_state_is_all_from_catalogs() {
    let data = [
        "dusk",
        "vossk",
        "kozzop",
        "redaktor",
        "invalid config",
        "Saved before the boss",
    ];
    // Core's problem with the library, which stays English like its errors.
    let unavailable = wineo_core::report::InstallReport::from(
        wineo_core::steam::AppState::Unavailable("/mnt/steam".into()),
    )
    .problem
    .expect("core says why");
    let data = [&data[..], &[unavailable.as_str()]].concat();
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        let mut app = crate::tests::app();
        for (place, card) in panel_cards() {
            app.cards = vec![card];
            app.selected = Some("dusk".into());
            sweep.look(
                &format!("the panel, {place}"),
                app.panel(&app.cards[0]),
                iced::Size::new(420.0, 900.0),
                &data,
            );
        }
        // Each operation a running game's panel shows, and the note a stop
        // leaves when the after hook had ended.
        use crate::{Operation, OperationKind};
        let running = crate::tests::card("dusk", State::Running, 60);
        for (place, kind, status, cancelled, after_hook) in [
            (
                "starting",
                OperationKind::Start,
                tr!("status-starting"),
                false,
                false,
            ),
            (
                "stopping",
                OperationKind::Stop,
                tr!("status-stopping"),
                false,
                false,
            ),
            (
                "force stopping",
                OperationKind::Stop,
                tr!("status-force-stopping"),
                true,
                false,
            ),
            (
                "canceling",
                OperationKind::Start,
                tr!("status-canceling"),
                true,
                false,
            ),
            (
                "an after hook",
                OperationKind::Stop,
                tr!("status-after-hook"),
                false,
                true,
            ),
        ] {
            app.cards = vec![running.clone()];
            app.selected = Some("dusk".into());
            app.operation = Some(Operation {
                name: "dusk".into(),
                kind,
                token: Some(wineo_core::cancel::Token::new()),
                cancelled,
                status,
                install_done: None,
                installing: false,
                after_hook,
            });
            app.force_stop_at = (place == "stopping")
                .then(|| ("dusk".into(), Instant::now() - Duration::from_secs(1)));
            sweep.look(
                &format!("the panel, {place}"),
                app.panel(&app.cards[0]),
                iced::Size::new(420.0, 900.0),
                &data,
            );
        }
        app.operation = None;
        app.force_stop_at = None;
        app.panel_note = Some(crate::worker::after_hook_ended_note());
        sweep.look(
            "the panel, after hook ended",
            app.panel(&app.cards[0]),
            iced::Size::new(420.0, 900.0),
            &data,
        );
        sweep.done();
    });
}

/// Under the pseudo-locale every variant of the shared pick list types
/// reads from a catalog, besides the names some of them carry.
#[test]
fn the_shared_pick_list_labels_are_all_from_catalogs() {
    use crate::version_picker::Branch;
    with_language(PSEUDO, || {
        let mut sweep = Sweep::default();
        let motion: Vec<String> = crate::motion::Choice::ALL
            .iter()
            .map(ToString::to_string)
            .collect();
        sweep.labels("motion", &motion, &[]);
        let branches = [(None, false), (Some("beta"), true), (Some("public"), false)].map(
            |(name, private)| {
                Branch {
                    name: name.map(str::to_owned),
                    private,
                }
                .to_string()
            },
        );
        sweep.labels("branches", &branches, &["beta", "public"]);
        let kinds = [
            crate::flow::new::Kind::Windows,
            crate::flow::new::Kind::Native,
        ]
        .map(|kind| kind.to_string());
        sweep.labels("kinds", &kinds, &[]);
        let sources = [
            crate::flow::new::Source::Empty,
            crate::flow::new::Source::Executable,
            crate::flow::new::Source::Installer,
        ]
        .map(|source| source.to_string());
        sweep.labels("sources", &sources, &[]);
        let showing = [None, Some("redaktor".to_owned())]
            .map(|target| crate::art_page::Showing(target).to_string());
        sweep.labels("Art's showing", &showing, &["redaktor"]);
        let languages = [
            crate::settings::appearance::LanguageChoice::System,
            crate::settings::appearance::LanguageChoice::Tag("en-US".into()),
            crate::settings::appearance::LanguageChoice::Tag("en-x-pseudo".into()),
        ]
        .map(|language| language.to_string());
        sweep.labels("languages", &languages, &["en-x-pseudo"]);
        sweep.done();
    });
}
