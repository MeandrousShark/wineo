use std::cell::RefCell;
use std::fs;
use std::sync::{Arc, Mutex};

use iced::keyboard::Modifiers;
use iced::{Rectangle, Size};
use jiff::civil::date;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use wineo_core::capabilities::Capabilities;
use wineo_core::details::{Genres, Links, Source};

use super::*;
use crate::layout_probe::{probe, texts};
use crate::pad::{Axis, PadEvent, PadId, Raw};
use crate::panel_buttons::tests::{Window, window};

thread_local! {
    /// The addresses the app asked the browser for on this thread.
    pub(super) static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

const SHORT: &str = "Defy the god of the dead.";
const STORE: &str = "https://store.steampowered.com/app/570";
const WIKI: &str = "https://www.pcgamingwiki.com/w/index.php?search=alpha";

fn long() -> String {
    "A rogue-like dungeon crawler in which you defy the god of the dead. ".repeat(60)
}

fn details(summary: Option<&str>) -> Details {
    Details {
        source: Source::Steam,
        language: Language::English,
        fetched: Timestamp::now(),
        summary: summary.map(str::to_owned),
        genres: Genres {
            known: vec![Genre::Action, Genre::Rpg],
            others: vec!["Roguelike".into()],
        },
        developers: vec!["Dev House".into(), "Dev Shed".into()],
        publishers: vec!["Pub House".into()],
        day: Some(Day::Released(date(2020, 9, 17))),
    }
}

/// What a read of alpha brings.
fn read_of(details: Option<Details>, store: Option<Store>) -> Read {
    Read {
        request: Request {
            name: "alpha".into(),
            title: "alpha".into(),
            language: Language::English,
            capabilities: Capabilities::current(),
            platform: Some(Platform::Windows),
        },
        store,
        shown: Shown {
            details,
            only_genres: None,
            links: Links {
                store: store.map(|_| STORE.into()),
                pcgamingwiki: WIKI.into(),
            },
        },
        rating: None,
        protondb: None,
        anticheat: None,
        given: None,
    }
}

fn steam(summary: &str) -> Read {
    read_of(Some(details(Some(summary))), Some(Store::Steam))
}

/// `read` as the answer to what the app asked last.
pub(crate) fn news(app: &App, read: Read) -> Message {
    Message::GameDetails(Event::Read(app.game_details.generation, Box::new(read)))
}

/// Alpha's panel with `read` shown.
fn showing(read: Read) -> Window {
    let mut window = window();
    window.send(news(&window.app, read));
    window
}

fn shown_in(window: &Window) -> Vec<String> {
    let app = &window.app;
    texts(app.panel(&app.cards[0]), Size::new(420.0, 1500.0))
}

/// What stands beside `label` in the panel.
fn beside(texts: &[String], label: &str) -> Option<String> {
    let at = texts.iter().position(|text| text == label)?;
    texts.get(at + 1).cloned()
}

/// Where `id` is on screen, scrolling counted.
fn place(window: &mut Window, id: &'static str) -> Rectangle {
    window.laid(|laid| {
        let found = Arc::new(Mutex::new(None));
        let sink = found.clone();
        laid.run(Box::new(iced::advanced::widget::operation::map(
            crate::library_menu::seek(Id::new(id), Some),
            move |place| *sink.lock().unwrap() = place,
        )));
        let found = found.lock().unwrap().unwrap_or_else(|| panic!("no {id}"));
        found.bounds
    })
}

fn offset(window: &mut Window, id: &'static str) -> f32 {
    scroller(window, id).1
}

/// What the scrollable `id` shows of the window, and how far it's scrolled.
fn scroller(window: &mut Window, id: &'static str) -> (Rectangle, f32) {
    struct Offset(Arc<Mutex<Option<(Rectangle, f32)>>>, &'static str);
    impl Operation for Offset {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn scrollable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _content_bounds: Rectangle,
            translation: Vector,
            _state: &mut dyn Scrollable,
        ) {
            if id == Some(&Id::new(self.1)) {
                *self.0.lock().unwrap() = Some((bounds, translation.y));
            }
        }
    }
    window.laid(|laid| {
        let found = Arc::new(Mutex::new(None));
        laid.run(Box::new(Offset(found.clone(), id)));
        found.lock().unwrap().unwrap_or_else(|| panic!("no {id}"))
    })
}

/// The panel shows all of `id`.
fn in_panel(window: &mut Window, id: &'static str) -> bool {
    let (view, _) = scroller(window, panel::PANEL_SCROLL_ID);
    let at = place(window, id);
    at.y >= view.y - 0.5 && at.y + at.height <= view.y + view.height + 0.5
}

/// Gives `id` the keyboard's focus, in view.
fn focus_on(window: &mut Window, id: &'static str) {
    window.run(crate::library_menu::focus(
        Id::new(id),
        panel::PANEL_SCROLL_ID,
    ));
    assert_eq!(window.focused(), [Id::new(id)]);
}

/// More from the keyboard, which brings it into view first.
fn open_more(window: &mut Window) {
    window.run(crate::library_menu::focus(
        Id::new(MORE_ID),
        panel::PANEL_SCROLL_ID,
    ));
    window.key(Named::Enter);
    assert!(window.app.summary_open());
}

fn stick(window: &mut Window, y: f32) {
    let pad = PadId::Gilrs(0);
    window.send(Message::Pad(PadEvent::RightStick(pad, Axis::Y, y)));
    window.send(Message::Pad(PadEvent::RightStick(pad, Axis::Y, 0.0)));
}

fn write(path: &std::path::Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Alpha with the id `key` in its config.
fn give_id(paths: &Paths, key: &str, id: &str) {
    let kind = if key == "app_id" {
        "kind = 'proxied'\nlauncher = 'steam'"
    } else {
        "prefix = '/games/alpha'\nrunner = 'wine'\narch = 'win64'"
    };
    let config = format!("schema_version = 1\n{kind}\n{key} = '{id}'\n");
    write(&paths.environment_config("alpha"), &config);
}

/// A Wine game on disk that no runner here starts.
pub(crate) fn lay_down(paths: &Paths, name: &str, more: &str) {
    let config = format!(
        "schema_version = 1\nprefix = '/games/{name}'\nrunner = 'no-such-runner'\n\
         arch = 'win64'\n{more}\n[targets.game]\nexe = 'C:\\game.exe'\ndefault = true\n"
    );
    write(&paths.environment_config(name), &config);
}

/// The anti-cheat list as core keeps it.
pub(crate) fn anticheat_list(paths: &Paths, entries: Value) {
    let contents = json!({
        "copy": {"fetched": "2026-12-01T00:00:00Z", "etag": null, "entries": entries},
        "failures": 0, "ask_again": "2027-01-01T00:00:00Z",
    });
    write(
        &paths.details_dir().join("anticheat.json"),
        &contents.to_string(),
    );
}

/// What ProtonDB said about a number, as core keeps it.
fn save_rating(paths: &Paths, app_id: u32, rating: Value) {
    let contents = json!({
        "app_id": app_id,
        "copy": {"fetched": "2026-12-01T00:00:00Z", "rating": rating},
        "failures": 0, "ask_again": "2027-01-01T00:00:00Z",
    });
    let name = format!("protondb-{app_id}.json");
    write(&paths.details_dir().join(name), &contents.to_string());
}

/// A file of details as core keeps them.
pub(crate) fn save(paths: &Paths, store: &str, id: &str, language: &str, record: Value) {
    let hash = Sha256::digest(id.as_bytes());
    let suffix = if store == "steam" {
        format!("-{language}")
    } else {
        String::new()
    };
    let contents = json!({
        "store": store, "id": id, "language": language,
        "copy": {"fetched": "2026-12-01T00:00:00Z", "record": record},
        "failures": 0, "ask_again": "2027-01-01T00:00:00Z",
    });
    let path = paths
        .details_dir()
        .join(format!("{store}-{hash:x}{suffix}.json"));
    write(&path, &contents.to_string());
}

fn asked(app: &App) -> Request {
    app.game_details
        .asked
        .clone()
        .expect("a read was asked for")
}

#[test]
fn the_block_is_between_the_tags_and_the_notes() {
    let mut window = showing(steam(SHORT));
    window.edit(|card| card.tags = vec!["cozy".into()]);
    let texts = shown_in(&window);
    let at = |wanted: &str| {
        texts
            .iter()
            .position(|text| text == wanted)
            .unwrap_or_else(|| panic!("no {wanted} in {texts:?}"))
    };
    let order = [
        "Tags",
        "About",
        SHORT,
        "Developer",
        "Publisher",
        "Genres",
        "Released",
        "Links",
        "Steam page",
        "PCGamingWiki",
        "Add notes",
    ]
    .map(at);
    assert!(order.is_sorted(), "{texts:?}");
    let value = |label| beside(&texts, label).unwrap();
    assert_eq!(value("Developer"), "Dev House, Dev Shed");
    assert_eq!(value("Publisher"), "Pub House");
    assert_eq!(value("Genres"), "Action, Role-playing, Roguelike");
    assert_eq!(value("Released"), "Sep 17, 2020");
}

#[test]
fn a_row_with_nothing_to_show_is_left_out() {
    let empty = Details {
        summary: None,
        genres: Genres::default(),
        developers: Vec::new(),
        publishers: Vec::new(),
        day: None,
        ..details(None)
    };
    let rows = ["About", "Developer", "Publisher", "Genres", "Released"];
    for (kept, details) in [
        ("About", {
            let summary = Some(SHORT.to_owned());
            Details {
                summary,
                ..empty.clone()
            }
        }),
        ("Developer", {
            let developers = vec!["Dev House".into()];
            Details {
                developers,
                ..empty.clone()
            }
        }),
        ("Publisher", {
            let publishers = vec!["Pub House".into()];
            Details {
                publishers,
                ..empty.clone()
            }
        }),
        ("Genres", {
            let genres = Genres {
                known: vec![Genre::Indie],
                others: Vec::new(),
            };
            Details {
                genres,
                ..empty.clone()
            }
        }),
        ("Released", {
            let day = Some(Day::Released(date(2020, 9, 17)));
            Details {
                day,
                ..empty.clone()
            }
        }),
    ] {
        let texts = shown_in(&showing(read_of(Some(details), None)));
        let there: Vec<_> = rows
            .into_iter()
            .filter(|row| texts.iter().any(|text| text == row))
            .collect();
        assert_eq!(there, [kept]);
        assert!(!texts.iter().any(|text| text == "On Steam since"));
    }
}

#[test]
fn a_game_with_no_details_shows_only_its_links() {
    let bare = shown_in(&window());
    let empty = shown_in(&showing(read_of(None, None)));
    assert_eq!(bare, empty, "the wiki's link waits for no read");
    let at = bare.iter().position(|text| text == "Links").unwrap();
    assert_eq!(bare[at + 1], "PCGamingWiki");
    assert_eq!(bare[at - 1], "never", "Last played is right above");
    assert_eq!(bare[at + 2], "Add notes");
}

#[test]
fn a_game_whose_config_is_broken_shows_none_of_it() {
    let mut window = showing(steam(SHORT));
    window.edit(|card| card.error = Some("broken".into()));
    let texts = shown_in(&window);
    assert!(!texts.iter().any(|text| text == "Links" || text == "About"));
}

#[test]
fn genres_alone_show_and_the_same_one_shows_once() {
    let mut read = read_of(None, None);
    read.shown.only_genres = Some(Details {
        summary: None,
        developers: Vec::new(),
        publishers: Vec::new(),
        day: None,
        genres: Genres {
            known: vec![Genre::Rpg],
            others: vec!["ROLE-PLAYING".into(), "Roguelike".into()],
        },
        ..details(None)
    });
    let texts = shown_in(&showing(read));
    assert_eq!(beside(&texts, "Genres").unwrap(), "Role-playing, Roguelike");
}

#[test]
fn a_first_day_on_steam_isnt_a_release_date() {
    let mut details = details(None);
    details.day = Some(Day::OnSteamSince(date(2019, 12, 10)));
    let texts = shown_in(&showing(read_of(Some(details), Some(Store::Steam))));
    assert_eq!(beside(&texts, "On Steam since").unwrap(), "Dec 10, 2019");
    assert!(!texts.iter().any(|text| text == "Released"));
}

#[test]
fn labels_genres_and_dates_are_translated_and_the_summary_isnt() {
    let window = showing(steam(SHORT));
    wineo_l10n::with_language("en-x-pirate", || {
        let texts = shown_in(&window);
        assert!(texts.iter().any(|text| text == SHORT));
        assert_eq!(beside(&texts, "Set sail").unwrap(), "Sep 17, 2020");
    });
    wineo_l10n::with_language("en-GB", || {
        let texts = shown_in(&window);
        assert_eq!(beside(&texts, "Released").unwrap(), "17 Sep 2020");
    });
}

#[test]
fn more_is_there_only_when_the_summary_is_cut() {
    let window = showing(steam(SHORT));
    assert!(!shown_in(&window).iter().any(|text| text == "More"));
    let window = showing(steam(&long()));
    assert!(shown_in(&window).iter().any(|text| text == "More"));
}

/// More is decided before the layout, by the width it's going to have. Two
/// summaries a word apart around the cut would show a wrong width.
#[test]
fn the_width_more_goes_by_is_the_one_its_drawn_at() {
    let mut window = showing(steam(SHORT));
    for width in [400.0, 480.0, 565.0, 600.0, 1200.0] {
        window.app.window_size = Size::new(width, 900.0);
        let found = window.laid(|laid| {
            struct Text(Arc<Mutex<f32>>);
            impl Operation for Text {
                fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                    operate(self);
                }

                fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
                    if text == SHORT {
                        *self.0.lock().unwrap() = bounds.width;
                    }
                }
            }
            let found = Arc::new(Mutex::new(0.0));
            laid.run(Box::new(Text(found.clone())));
            *found.lock().unwrap()
        });
        assert!(
            (found - window.app.details_width()).abs() < 0.01,
            "{width}: {found} and {}",
            window.app.details_width()
        );
    }
}

#[test]
fn resizing_decides_more_again() {
    let mut window = showing(steam(&"Six words that go on. ".repeat(8)));
    let cut = |window: &Window| window.app.summary_cut(&window.app.cards[0]);
    assert!(!cut(&window));
    window.app.window_size = Size::new(400.0, 600.0);
    assert!(cut(&window));
    window.app.window_size = Size::new(1200.0, 600.0);
    assert!(!cut(&window));
    window.send(news(&window.app, steam(&long())));
    assert!(cut(&window));
}

#[test]
fn a_read_takes_what_each_store_has_saved() {
    let window = window();
    let paths = &window.app.paths;
    let request = asked(&window.app);
    let record = json!({
        "summary": SHORT, "developers": ["Dev House"], "released": "2020-09-17",
    });

    give_id(paths, "app_id", "570");
    save(paths, "steam", "570", "en", record.clone());
    let steam = read(paths, &request);
    assert_eq!(steam.store, Some(Store::Steam));
    assert_eq!(steam.shown.links.store.as_deref(), Some(STORE));
    assert_eq!(steam.shown.links.pcgamingwiki, WIKI);
    let known = steam.shown.known().unwrap();
    assert_eq!(known.summary.as_deref(), Some(SHORT));
    assert_eq!(known.day, Some(Day::Released(date(2020, 9, 17))));

    // GOG's page is known only from its product.
    give_id(paths, "gog_id", "1207658924");
    save(paths, "gog", "1207658924", "en", record.clone());
    let gog = read(paths, &request);
    assert_eq!(
        (gog.store, gog.shown.links.store.clone()),
        (Some(Store::Gog), None)
    );
    assert!(gog.shown.known().is_some());
    let product = json!({"fetched_at": 0, "product": {
        "id": 1207658924, "title": "T", "slug": "alpha_game", "game_type": null,
        "compatibility": {"windows": true, "mac": false, "linux": false},
        "languages": {}, "images": {}, "installers": [], "patches": [],
        "dlc_ids": [], "dlcs": [],
    }});
    write(&paths.gog_product_cache(1207658924), &product.to_string());
    assert_eq!(
        read(paths, &request).shown.links.store.as_deref(),
        Some("https://www.gog.com/game/alpha_game")
    );

    give_id(paths, "epic_id", "AppEpic");
    save(paths, "epic", "AppEpic", "en", record);
    let epic = read(paths, &request);
    assert_eq!(
        (epic.store, epic.shown.links.store.clone()),
        (Some(Store::Epic), None)
    );
    assert!(epic.shown.known().is_some());

    // The old id's details don't stay with the game.
    give_id(paths, "epic_id", "AppOther");
    assert!(read(paths, &request).shown.known().is_none());
    fs::remove_file(paths.environment_config("alpha")).unwrap();
    let gone = read(paths, &request);
    assert!(gone.store.is_none() && gone.shown.known().is_none());
    assert_eq!(gone.shown.links.pcgamingwiki, WIKI);
}

#[test]
fn each_game_is_read_once_and_late_answers_are_dropped() {
    let mut window = showing(steam(SHORT));
    let asked_for = window.app.game_details.generation;
    window.send(Message::OverlayInput);
    assert_eq!(window.app.game_details.generation, asked_for);

    let late = news(&window.app, steam("Late news."));
    window.send(Message::OpenCard("beta".into()));
    assert_eq!(asked(&window.app).name, "beta");
    let beta = |window: &Window| {
        let app = &window.app;
        texts(app.panel(&app.cards[1]), Size::new(420.0, 1500.0))
    };
    assert!(!beta(&window).iter().any(|text| text == "About"), "alpha's");
    window.send(late);
    assert!(!beta(&window).iter().any(|text| text == "About"));

    // Back on alpha, the first visit's answer is still too late.
    let first = Message::GameDetails(Event::Read(asked_for, Box::new(steam("Late news."))));
    window.send(Message::OpenCard("alpha".into()));
    window.send(first);
    assert!(!shown_in(&window).iter().any(|text| text == "Late news."));
    window.send(news(&window.app, steam("News.")));
    assert!(shown_in(&window).iter().any(|text| text == "News."));
}

#[test]
fn an_answer_on_its_way_is_dropped_once_the_library_is_read_again() {
    let mut window = showing(steam(SHORT));
    let late = news(&window.app, steam("The old id's."));
    let cards = window.app.cards.clone();
    window.send(Message::Loaded(Ok(cards)));
    window.send(late);
    let texts = shown_in(&window);
    assert!(texts.iter().any(|text| text == SHORT), "it stays till then");
    window.send(news(&window.app, read_of(None, None)));
    assert!(!shown_in(&window).iter().any(|text| text == SHORT));
}

/// A real read comes back whenever its thread gets to it, so no test may
/// see one it didn't send.
#[test]
fn a_real_read_never_reaches_a_test_window() {
    let mut window = showing(steam(SHORT));
    let read = news(&window.app, steam("A real one."));
    window.run(Task::done(read));
    assert!(shown_in(&window).iter().any(|text| text == SHORT));
}

#[test]
fn a_new_title_is_asked_about_and_a_closed_panel_about_nothing() {
    let mut window = showing(steam(SHORT));
    let mut cards = window.app.cards.clone();
    cards[0].display_title = "Alpha 2".into();
    window.send(Message::Loaded(Ok(cards)));
    assert_eq!(asked(&window.app).title, "Alpha 2");
    // One that changes without the library being read again, as the language
    // can.
    let before = window.app.details_request();
    window.edit(|card| card.display_title = "Alpha 3".into());
    let _ = window.app.sync_game_details(before.as_ref());
    assert_eq!(asked(&window.app).title, "Alpha 3");
    window.send(Message::ClosePanel);
    assert!(window.app.game_details.asked.is_none());
    // The panel slides away with what it had.
    assert!(shown_in(&window).iter().any(|text| text == SHORT));
}

/// What a rescan reads, run as the subscription would.
fn rescan(window: &mut Window) -> bool {
    let watch = window.app.shown.clone();
    let scan = crate::rescan::read(&window.app.paths, &watch, false, None);
    let details = watch
        .changes(scan, Timestamp::now())
        .and_then(|scan| scan.details.is_some().then_some(scan));
    let Some(mut scan) = details else {
        return false;
    };
    // Alpha's card is made up, and its config has no exe to find.
    scan.library = None;
    window.send(Message::Rescanned(Box::new(scan)));
    true
}

#[test]
fn details_that_change_on_disk_show_up_by_themselves() {
    let mut window = window();
    give_id(&window.app.paths, "app_id", "570");
    assert!(!rescan(&mut window), "before the panel's own first read");
    let first = read(&window.app.paths, &asked(&window.app));
    window.send(news(&window.app, first));
    assert!(!rescan(&mut window), "nothing changed");

    save(
        &window.app.paths,
        "steam",
        "570",
        "en",
        json!({"summary": SHORT}),
    );
    assert!(rescan(&mut window));
    assert!(shown_in(&window).iter().any(|text| text == SHORT));
    assert!(!rescan(&mut window), "it's compared with what shows now");

    // One read before the panel turned to another game is no news of it.
    save(
        &window.app.paths,
        "steam",
        "570",
        "en",
        json!({"summary": "Newer."}),
    );
    let watch = window.app.shown.clone();
    let scan = crate::rescan::read(&window.app.paths, &watch, false, None);
    window.send(Message::OpenCard("beta".into()));
    assert!(watch.current(scan).details.is_none());
}

/// A panel short enough to scroll, with nothing known about alpha.
fn scrolling() -> Window {
    let mut window = showing(read_of(None, None));
    window.app.window_size = Size::new(1200.0, 520.0);
    window
}

#[test]
fn news_moves_neither_the_focus_nor_what_has_it() {
    for id in [
        panel::PANEL_PLAY_ID,
        crate::notes_dialog::PANEL_BUTTON_ID,
        WIKI_ID,
    ] {
        let mut window = scrolling();
        window.run(crate::library_menu::focus(
            Id::new(id),
            panel::PANEL_SCROLL_ID,
        ));
        let before = place(&mut window, id);
        window.send(news(&window.app, steam(&long())));
        assert!(shown_in(&window).iter().any(|text| text == "About"));
        assert_eq!(window.focused(), [Id::new(id)]);
        let after = place(&mut window, id);
        assert!(
            (after.y - before.y).abs() < 0.5,
            "{id}: {before:?} {after:?}"
        );
        // And as it goes again, as far as the panel can still scroll.
        window.send(news(&window.app, steam(SHORT)));
        assert_eq!(window.focused(), [Id::new(id)]);
        let back = place(&mut window, id);
        assert!((back.y - before.y).abs() < 0.5, "{id}: {before:?} {back:?}");
    }
}

#[test]
fn news_doesnt_move_the_controllers_button() {
    // The star still shows above the wiki's link, and isn't what's held.
    for spot in [Spot::Play, Spot::Notes, Spot::Settings, Spot::Wiki] {
        let mut window = scrolling();
        window.go(spot);
        let id = match spot {
            Spot::Play => panel::PANEL_PLAY_ID,
            Spot::Notes => crate::notes_dialog::PANEL_BUTTON_ID,
            Spot::Wiki => WIKI_ID,
            _ => panel::PANEL_SETTINGS_ID,
        };
        let before = place(&mut window, id);
        window.send(news(&window.app, steam(&long())));
        assert_eq!(window.at(), Some(spot));
        let after = place(&mut window, id);
        assert!(
            (after.y - before.y).abs() < 0.5,
            "{id}: {before:?} {after:?}"
        );
    }
}

/// The panel keeps still around the link that takes the focus over.
#[test]
fn a_control_that_news_takes_away_leaves_the_focus_to_the_nearest_link() {
    let long = long();
    let full = steam(&long);
    let no_id = read_of(Some(details(Some(&long))), None);
    let neither = read_of(Some(details(Some(SHORT))), None);
    for (held, news_of, next) in [
        (STORE_PAGE_ID, no_id, WIKI_ID),
        (MORE_ID, steam(SHORT), STORE_PAGE_ID),
        (MORE_ID, neither.clone(), WIKI_ID),
        (STORE_PAGE_ID, neither, WIKI_ID),
    ] {
        let mut window = showing(full.clone());
        window.app.window_size = Size::new(1200.0, 520.0);
        // Far enough down that the panel can still scroll both ways.
        focus_on(&mut window, WIKI_ID);
        focus_on(&mut window, held);
        let before = place(&mut window, next);
        assert!(offset(&mut window, panel::PANEL_SCROLL_ID) > 100.0);
        window.send(news(&window.app, news_of));
        assert_eq!(window.focused(), [Id::new(next)], "{held}");
        assert!(in_panel(&mut window, next), "{held}");
        let after = place(&mut window, next);
        assert!(
            (after.y - before.y).abs() < 0.5,
            "{held}: {before:?} {after:?}"
        );
    }
}

#[test]
fn the_link_that_takes_the_focus_over_comes_into_view() {
    let mut window = showing(steam(&long()));
    window.app.window_size = Size::new(1200.0, 420.0);
    focus_on(&mut window, MORE_ID);
    assert!(!in_panel(&mut window, STORE_PAGE_ID));
    window.send(news(&window.app, steam(&"Two lines of it. ".repeat(5))));
    assert_eq!(window.focused(), [Id::new(STORE_PAGE_ID)]);
    assert!(in_panel(&mut window, STORE_PAGE_ID));
}

/// Another button lit by itself would change what a press does.
#[test]
fn a_link_that_goes_leaves_the_controller_on_nothing_and_the_panel_still() {
    let mut window = showing(steam(SHORT));
    window.app.window_size = Size::new(1200.0, 520.0);
    window.go(Spot::StorePage);
    let before = place(&mut window, WIKI_ID);
    window.send(news(
        &window.app,
        read_of(Some(details(Some(&long()))), None),
    ));
    assert_eq!(window.at(), None);
    assert_eq!(window.focused(), []);
    assert!((place(&mut window, WIKI_ID).y - before.y).abs() < 0.5);
    window.push();
    assert_eq!(window.at(), Some(Spot::Wiki));

    // Nor does a link out of view come into it.
    let mut window = showing(steam(&long()));
    window.app.window_size = Size::new(1200.0, 420.0);
    window.go(Spot::About);
    assert!(!in_panel(&mut window, STORE_PAGE_ID));
    let before = place(&mut window, STORE_PAGE_ID);
    window.send(news(&window.app, steam(&"Two lines of it. ".repeat(5))));
    assert_eq!(window.at(), None);
    assert!((place(&mut window, STORE_PAGE_ID).y - before.y).abs() < 0.5);
}

#[test]
fn news_leaves_a_scrolled_panel_where_it_is() {
    let mut window = scrolling();
    window.run(
        iced::advanced::widget::operate(crate::logview::scroll_by(panel::PANEL_SCROLL_ID, ALL))
            .discard(),
    );
    assert!(offset(&mut window, panel::PANEL_SCROLL_ID) > 0.0);
    let play = panel::PANEL_PLAY_ID;
    let before = place(&mut window, play);
    window.send(news(&window.app, steam(&long())));
    assert!((place(&mut window, play).y - before.y).abs() < 0.5);
    assert_eq!(window.focused(), []);
}

#[test]
fn a_newly_opened_game_doesnt_scroll_by_itself() {
    let mut window = scrolling();
    window.run(
        iced::advanced::widget::operate(crate::logview::scroll_by(panel::PANEL_SCROLL_ID, 40.0))
            .discard(),
    );
    window.app.game_details.read = None;
    window.send(news(&window.app, steam(&long())));
    assert_eq!(offset(&mut window, panel::PANEL_SCROLL_ID), 40.0);
}

#[test]
fn more_opens_the_rest_and_escape_goes_back_to_it() {
    let mut window = showing(steam(&long()));
    window.app.window_size = Size::new(1200.0, 420.0);
    window.run(crate::library_menu::focus(
        Id::new(MORE_ID),
        panel::PANEL_SCROLL_ID,
    ));
    let before = place(&mut window, MORE_ID);
    window.key(Named::Enter);
    assert!(window.app.summary_open());
    assert_eq!(window.focused(), [Id::new(BACK_ID)]);
    let view = texts(window.app.summary_view().unwrap(), Size::new(430.0, 420.0));
    assert_eq!(view, ["alpha", "Back", &long()]);
    window.key(Named::Escape);
    assert!(!window.app.summary_open() && window.app.panel_open);
    assert_eq!(window.focused(), [Id::new(MORE_ID)]);
    assert_eq!(place(&mut window, MORE_ID), before);
}

#[test]
fn every_way_back_closes_only_the_summary() {
    type Close = fn(&mut Window);
    let ways: [(&str, Close); 5] = [
        ("Escape", |window| window.key(Named::Escape)),
        ("the mouse's Back", |window| window.send(Message::MouseBack)),
        ("its button", |window| window.click(Id::new(BACK_ID))),
        ("Enter on its button", |window| window.key(Named::Enter)),
        ("the controller's Back", |window| window.tap(Raw::East)),
    ];
    for (name, close) in ways {
        let mut window = showing(steam(&long()));
        window.click(Id::new(MORE_ID));
        assert!(window.app.summary_open(), "{name}");
        close(&mut window);
        assert!(!window.app.summary_open(), "{name}");
        assert!(window.app.panel_open, "{name}");
        assert_eq!(window.app.selected.as_deref(), Some("alpha"), "{name}");
        assert!(window.app.operation.is_none(), "{name}");
        assert_eq!(window.focused(), [Id::new(MORE_ID)], "{name}");
    }
}

#[test]
fn the_controller_opens_scrolls_and_leaves_the_summary() {
    let mut window = showing(steam(&long()));
    window.go(Spot::About);
    window.confirm();
    assert!(window.app.summary_open());
    stick(&mut window, -1.0);
    assert_eq!(offset(&mut window, SCROLL_ID), STEP);
    window.tap(Raw::DPadDown);
    assert_eq!(offset(&mut window, SCROLL_ID), 2.0 * STEP);
    stick(&mut window, 1.0);
    assert_eq!(offset(&mut window, SCROLL_ID), STEP);
    window.tap(Raw::DPadLeft);
    assert_eq!(offset(&mut window, SCROLL_ID), STEP);
    window.tap(Raw::East);
    assert!(!window.app.summary_open());
    assert_eq!(window.at(), Some(Spot::About), "back where it was");
    // Its button has the focus, so Confirm is that button too.
    window.confirm();
    assert!(window.app.summary_open());
    window.confirm();
    assert!(!window.app.summary_open());
    assert_eq!(window.at(), Some(Spot::About));
}

#[test]
fn the_stick_scrolls_a_summary_the_mouse_opened() {
    let mut window = showing(steam(&long()));
    window.click(Id::new(MORE_ID));
    assert!(!window.app.on_panel_buttons());
    stick(&mut window, -1.0);
    assert_eq!(offset(&mut window, SCROLL_ID), STEP);
    assert_eq!(window.at(), None);
}

#[test]
fn a_stick_held_past_the_summary_doesnt_go_on() {
    let mut window = showing(steam(&long()));
    window.click(Id::new(MORE_ID));
    let pad = PadId::Gilrs(0);
    window.send(Message::Pad(PadEvent::RightStick(pad, Axis::Y, -1.0)));
    assert!(window.app.pads.repeat_due().is_some());
    window.key(Named::Escape);
    assert!(window.app.pads.repeat_due().is_none());
}

#[test]
fn keys_scroll_the_summary_and_reach_nothing_else() {
    let mut window = showing(steam(&long()));
    window.app.window_size = Size::new(1200.0, 420.0);
    open_more(&mut window);
    window.key(Named::ArrowDown);
    window.key(Named::ArrowDown);
    window.key(Named::ArrowUp);
    assert_eq!(offset(&mut window, SCROLL_ID), STEP);
    window.key(Named::PageDown);
    let page = offset(&mut window, SCROLL_ID);
    assert!(page > 2.0 * STEP);
    window.key(Named::PageUp);
    assert_eq!(offset(&mut window, SCROLL_ID), STEP);
    window.key(Named::End);
    let end = offset(&mut window, SCROLL_ID);
    assert!(end > page);
    window.key(Named::ArrowDown);
    assert_eq!(offset(&mut window, SCROLL_ID), end);
    window.key(Named::Home);
    assert_eq!(offset(&mut window, SCROLL_ID), 0.0);
    window.key(Named::Tab);
    assert_eq!(window.focused(), [Id::new(BACK_ID)]);
    for typed in ["f", "h", "r", "/", " "] {
        let marked = window.app.marked.len();
        window.key_with(Key::Character(typed.into()), Modifiers::empty());
        assert!(!window.app.cards[0].favorite && !window.app.cards[0].hidden);
        assert_eq!(window.app.marked.len(), marked);
        // A space presses the focused Back.
        if !window.app.summary_open() {
            assert_eq!(typed, " ");
        }
    }
    open_more(&mut window);
    window.key(Named::Delete);
    assert!(window.app.removal.is_none() && window.app.summary_open());
    window.key_with(Key::Character("2".into()), Modifiers::COMMAND);
    assert_eq!(window.app.section, crate::sidebar::Section::Library);
}

#[test]
fn nothing_behind_the_summary_takes_input() {
    let mut window = showing(steam(&long()));
    window.click(Id::new(MORE_ID));
    for message in [
        Message::Play,
        Message::OpenSettings,
        Message::OpenArt,
        Message::Add,
        Message::ClosePanel,
        Message::OpenCard("beta".into()),
        Message::GameDetails(Event::Open(WIKI.into())),
        Message::Notes(crate::notes_dialog::Event::Open("alpha".into())),
        Message::Remove("alpha".into()),
        Message::SnapshotsEnvironment("alpha".into()),
        Message::Version(crate::version_picker::Event::Open("alpha".into())),
    ] {
        let said = format!("{message:?}");
        window.send(message);
        assert!(window.app.summary_open() && window.app.panel_open, "{said}");
        assert!(!window.app.panel_hidden(), "{said}");
        assert!(
            window.app.notes.is_none() && window.app.removal.is_none(),
            "{said}"
        );
        assert_eq!(window.app.selected.as_deref(), Some("alpha"), "{said}");
        assert!(window.app.operation.is_none(), "{said}");
    }
    assert!(OPENED.take().is_empty());
}

#[test]
fn news_keeps_the_summary_open_until_there_is_none() {
    let mut window = showing(steam(&long()));
    window.app.window_size = Size::new(1200.0, 420.0);
    open_more(&mut window);
    window.key(Named::ArrowDown);
    let newer = format!("Now with more. {}", long());
    window.send(news(&window.app, steam(&newer)));
    assert_eq!(window.focused(), [Id::new(BACK_ID)]);
    assert_eq!(offset(&mut window, SCROLL_ID), STEP);
    let view = texts(window.app.summary_view().unwrap(), Size::new(430.0, 420.0));
    assert_eq!(view[2], newer);
    window.send(news(&window.app, read_of(None, None)));
    assert!(!window.app.summary_open());

    // A game that goes takes its summary along.
    let mut window = showing(steam(&long()));
    open_more(&mut window);
    let cards = window.app.cards[1..].to_vec();
    window.send(Message::Loaded(Ok(cards)));
    assert!(!window.app.summary_open());
    assert!(window.app.summary_view().is_none());
}

/// Alpha's panel in a short window, with its summary open.
fn reading() -> Window {
    let mut window = showing(steam(&long()));
    window.app.window_size = Size::new(1200.0, 420.0);
    open_more(&mut window);
    window
}

#[test]
fn a_summary_closes_onto_more_or_else_the_wiki() {
    // Renamed meanwhile, alpha keeps its panel, and its summary at first.
    let renamed = |summary: &str| {
        let mut window = reading();
        let mut cards = window.app.cards.clone();
        cards[0].display_title = "Alpha 2".into();
        window.send(Message::Loaded(Ok(cards)));
        let mut read = steam(summary);
        read.request.title = "Alpha 2".into();
        window.send(news(&window.app, read));
        assert!(window.app.summary_open());
        assert_eq!(window.focused(), [Id::new(BACK_ID)]);
        window
    };
    for (summary, next) in [(long().as_str(), MORE_ID), (SHORT, WIKI_ID)] {
        let mut window = renamed(summary);
        window.key(Named::Escape);
        assert!(!window.app.summary_open() && window.app.panel_open);
        assert_eq!(window.focused(), [Id::new(next)]);
        assert!(in_panel(&mut window, next), "{next}");
    }
    // News that closes it by itself.
    let mut window = reading();
    window.send(news(&window.app, read_of(None, None)));
    assert!(!window.app.summary_open());
    assert_eq!(window.focused(), [Id::new(WIKI_ID)]);
    assert!(in_panel(&mut window, WIKI_ID));
}

/// The news and the close it brings each scroll, in either order, so the
/// news can't count on the other to show the link.
#[test]
fn a_link_about_to_get_the_focus_is_held_in_view() {
    let mut window = reading();
    let places = [MORE_ID, STORE_PAGE_ID, WIKI_ID].map(|id| (id, place(&mut window, id).y));
    assert!(!in_panel(&mut window, STORE_PAGE_ID));
    let anchor = Anchor {
        id: Id::new(MORE_ID),
        at: places[0].1,
        focused: false,
        links: places[1..]
            .iter()
            .map(|(id, at)| (Id::new(id), *at))
            .collect(),
    };
    window.app.game_details.read = Some(steam(&"Two lines of it. ".repeat(5)));
    window.app.game_details.cut.set(None);
    let hold = window.app.hold(anchor);
    window.run(hold);
    assert!(in_panel(&mut window, STORE_PAGE_ID));
}

#[test]
fn a_summary_whose_game_goes_leaves_the_focus_as_a_closed_panel_does() {
    let right = |window: &mut Window| {
        window.app.panel_motion.snap(false);
        let focused = window.focused();
        window.key(Named::ArrowRight);
        (focused, window.app.selected.is_some())
    };
    let mut closed = showing(steam(&long()));
    focus_on(&mut closed, MORE_ID);
    closed.send(Message::ClosePanel);
    let expected = right(&mut closed);
    assert_eq!(expected, (Vec::new(), true));

    let mut gone = reading();
    let cards = gone.app.cards[1..].to_vec();
    gone.send(Message::Loaded(Ok(cards)));
    assert!(!gone.app.summary_open() && !gone.app.panel_open);
    assert_eq!(gone.focused(), []);
    assert_eq!(right(&mut gone), expected);
}

#[test]
fn news_behind_the_summary_leaves_more_where_it_was() {
    // Cut before its blank lines, so shorter than the next one, with the star still above it.
    let mut window = showing(steam(&format!("Short.\n\n\n\n{}", long())));
    window.app.window_size = Size::new(1200.0, 560.0);
    window.run(crate::library_menu::focus(
        Id::new(MORE_ID),
        panel::PANEL_SCROLL_ID,
    ));
    window.key(Named::Enter);
    let before = place(&mut window, MORE_ID);
    let scrolled = offset(&mut window, panel::PANEL_SCROLL_ID);
    window.send(news(&window.app, steam(&long())));
    assert!(offset(&mut window, panel::PANEL_SCROLL_ID) > scrolled);
    window.key(Named::Escape);
    assert_eq!(window.focused(), [Id::new(MORE_ID)]);
    assert!((place(&mut window, MORE_ID).y - before.y).abs() < 0.5);
}

#[test]
fn tab_and_the_controller_take_more_and_the_links_in_order() {
    let mut window = showing(steam(&long()));
    let spots = [
        Spot::About,
        Spot::StorePage,
        Spot::Wiki,
        Spot::Notes,
        Spot::Play,
    ];
    let buttons: Vec<_> = window
        .app
        .panel_buttons(&window.app.cards[0])
        .into_iter()
        .map(|button| button.spot)
        .filter(|spot| spots.contains(spot))
        .collect();
    assert_eq!(buttons, spots);

    window.run(iced::widget::operation::focus(Id::new(MORE_ID)));
    for id in [
        STORE_PAGE_ID,
        WIKI_ID,
        crate::notes_dialog::PANEL_BUTTON_ID,
        panel::PANEL_PLAY_ID,
    ] {
        window.run(iced::widget::operation::focus_next());
        assert_eq!(window.focused(), [Id::new(id)]);
    }

    window.go(Spot::About);
    stick(&mut window, -1.0);
    assert_eq!(window.at(), Some(Spot::StorePage));
    window.send(Message::Pad(PadEvent::RightStick(
        PadId::Gilrs(0),
        Axis::X,
        1.0,
    )));
    window.send(Message::Pad(PadEvent::RightStick(
        PadId::Gilrs(0),
        Axis::X,
        0.0,
    )));
    assert_eq!(window.at(), Some(Spot::Wiki));
    stick(&mut window, -1.0);
    assert_eq!(window.at(), Some(Spot::Notes));
    stick(&mut window, 1.0);
    assert_eq!(window.at(), Some(Spot::StorePage));
    stick(&mut window, 1.0);
    assert_eq!(window.at(), Some(Spot::About));
}

/// Every control the panel scrolls, the ones it had before the details too.
#[test]
fn tab_brings_each_of_the_panels_controls_into_view() {
    let controls = [
        MORE_ID,
        STORE_PAGE_ID,
        WIKI_ID,
        crate::notes_dialog::PANEL_BUTTON_ID,
        panel::PANEL_PLAY_ID,
        panel::PANEL_SETTINGS_ID,
        panel::PANEL_ART_ID,
        panel::PANEL_ACTIONS_ID,
    ];
    let short = || {
        let mut window = showing(steam(&long()));
        window.app.window_size = Size::new(1200.0, 420.0);
        window
    };
    for chips in [false, true] {
        let mut window = short();
        if chips {
            let filter = crate::filter_control::Event::ExcludeStore(Store::Gog);
            window.send(Message::Filter(filter));
            let button = Rectangle::new(iced::Point::new(300.0, 20.0), Size::new(80.0, 32.0));
            let button = crate::filter_control::Event::ButtonBounds(button);
            window.send(Message::Filter(button));
            assert!(window.app.filter_tab().is_some());
        }
        window.run(iced::widget::operation::focus(Id::new(
            crate::library_actions::PANEL_FAVORITE_ID,
        )));
        for id in controls {
            window.key(Named::Tab);
            assert_eq!(window.focused(), [Id::new(id)], "{chips}");
            assert!(in_panel(&mut window, id), "{id} {chips}");
        }
        for id in controls.into_iter().rev().skip(1) {
            window.key_with(Key::Named(Named::Tab), Modifiers::SHIFT);
            assert_eq!(window.focused(), [Id::new(id)], "{chips}");
            assert!(in_panel(&mut window, id), "back to {id} {chips}");
        }
    }
    // On from the controller's highlight, too.
    let mut window = short();
    window.go(Spot::About);
    assert!(!in_panel(&mut window, STORE_PAGE_ID));
    window.key(Named::Tab);
    assert_eq!(window.focused(), [Id::new(STORE_PAGE_ID)]);
    assert!(in_panel(&mut window, STORE_PAGE_ID));
}

#[test]
fn a_link_opens_the_browser_at_its_address() {
    OPENED.take();
    let mut window = showing(steam(&long()));
    window.click(Id::new(STORE_PAGE_ID));
    window.click(Id::new(WIKI_ID));
    assert_eq!(OPENED.take(), [STORE, WIKI]);
    window.go(Spot::StorePage);
    window.confirm();
    window.go(Spot::Wiki);
    window.confirm();
    assert_eq!(OPENED.take(), [STORE, WIKI]);
    // A title is one part of the address whatever is in it.
    window.edit(|card| card.display_title = "Q&A: 50% off?".into());
    window.click(Id::new(WIKI_ID));
    assert_eq!(
        OPENED.take(),
        ["https://www.pcgamingwiki.com/w/index.php?search=Q%26A%3A+50%25+off%3F"]
    );
}

#[test]
fn a_browser_that_wont_open_is_a_message() {
    let answer = |program: &str| {
        let task = ask_opener(std::process::Command::new(program));
        let mut stream = iced_runtime::task::into_stream(task).unwrap();
        let action = iced::futures::executor::block_on(iced::futures::StreamExt::next(&mut stream));
        let Some(iced_runtime::Action::Output(message)) = action else {
            panic!("no answer");
        };
        message
    };
    let mut window = showing(steam(SHORT));
    window.send(answer("true"));
    assert!(window.app.feature_notice.is_none());
    window.send(answer("false"));
    let (said, _) = window.app.feature_notice.clone().unwrap();
    assert_eq!(
        said.english(),
        "Couldn't open the page: false failed: exit status: 1"
    );
    window.send(answer("/nonexistent/open"));
    let (said, _) = window.app.feature_notice.clone().unwrap();
    assert!(
        said.english()
            .starts_with("Couldn't open the page: Failed to run /nonexistent/open")
    );
    let shown = texts(window.app.view(), window.app.window_size);
    assert!(
        shown
            .iter()
            .any(|text| text.starts_with("Couldn't open the page"))
    );
}

#[test]
fn a_mac_shows_it_all_for_a_game_with_a_steam_number() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    give_id(&paths, "app_id", "570");
    save(
        &paths,
        "steam",
        "570",
        "en",
        json!({
            "summary": long(), "developers": ["Dev House"], "publishers": ["Pub House"],
            "tags": [19], "released": "2020-09-17",
        }),
    );
    let (mut app, _) = App::boot_on(paths, Capabilities::MACOS);
    let loaded = crate::library::load_library_on(
        &app.paths,
        Capabilities::MACOS,
        &wineo_core::library::load(&app.paths),
        None,
        None,
    )
    .unwrap();
    let _ = app.update(Message::Loaded(Ok(loaded.cards)));
    assert!(app.cards[0].refused.is_some(), "a Mac can't start it");
    let _ = app.update(Message::OpenCard("alpha".into()));
    let read = read(&app.paths, &asked(&app));
    let generation = app.game_details.generation;
    let _ = app.update(Message::GameDetails(Event::Placed(
        generation,
        Box::new(read),
        None,
    )));
    let texts = texts(app.panel(&app.cards[0]), Size::new(420.0, 1500.0));
    for wanted in [
        "About",
        "More",
        "Developer",
        "Publisher",
        "Genres",
        "Released",
        "Steam page",
        "PCGamingWiki",
    ] {
        assert!(
            texts.iter().any(|text| text == wanted),
            "{wanted}: {texts:?}"
        );
    }
    let spots: Vec<_> = app
        .panel_buttons(&app.cards[0])
        .into_iter()
        .map(|button| button.spot)
        .collect();
    for spot in [Spot::About, Spot::StorePage, Spot::Wiki] {
        assert!(spots.contains(&spot), "{spot:?}");
    }
}

/// Long names, one with nowhere to break, and ten genres.
fn crowded() -> Read {
    let mut details = details(Some(&long()));
    details.developers = vec![
        "The Exceedingly Long Development Collective of Northern Somewhere".into(),
        "Unbreakabledevelopmentstudionamethatgoesonandonwithoutasinglespace".into(),
    ];
    details.publishers = details.developers.clone();
    details.genres = Genres {
        known: vec![
            Genre::Action,
            Genre::Rpg,
            Genre::HackAndSlash,
            Genre::Survival,
            Genre::Indie,
        ],
        others: (1..=5)
            .map(|number| format!("Some Lesser Known Genre {number}"))
            .collect(),
    };
    details.day = Some(Day::OnSteamSince(date(2019, 12, 10)));
    read_of(Some(details), Some(Store::Steam))
}

#[test]
fn it_all_fits_the_smallest_windows_in_every_language() {
    let mut languages = 0;
    for language in wineo_l10n::listed() {
        wineo_l10n::with_language(language.tag, || {
            for size in [Size::new(500.0, 300.0), Size::new(400.0, 600.0)] {
                let case = format!("{} at {size:?}", language.tag);
                let mut window = showing(crowded());
                window.app.window_size = size;
                window.app.cards[0].display_title =
                    "An Exceedingly Long Title: Unbreakablesubtitlethatgoesonandonandonforever"
                        .into();
                let width = window.app.details_width();
                let frame = Rectangle::with_size(Size::new(width, 2000.0));
                let block = |app: &App| {
                    let mut block = app.details_block(&app.cards[0]);
                    probe(&mut block, frame.size()).outside(frame)
                };
                assert_eq!(block(&window.app), [], "{case}");
                // The clamped summary isn't one `shown` can measure.
                let mut rows = crowded();
                rows.shown.details.as_mut().unwrap().summary = None;
                let rows = showing(rows);
                let shown = crate::layout_probe::shown(
                    rows.app.details_block(&rows.app.cards[0]),
                    frame.size(),
                );
                for text in shown {
                    assert!(text.line <= text.bounds.width + 1.0, "{case}: {text:?}");
                }
                for id in [MORE_ID, STORE_PAGE_ID, WIKI_ID] {
                    window.run(crate::library_menu::focus(
                        Id::new(id),
                        panel::PANEL_SCROLL_ID,
                    ));
                    let at = place(&mut window, id);
                    assert_eq!(at.height, ui::BUTTON_HEIGHT, "{case}: {id}");
                    assert!(
                        at.x >= crate::sidebar::WIDTH
                            && at.x + at.width <= size.width
                            // At 300 the art and title leave the panel's
                            // buttons no room, these or any other.
                            && (size.height < 400.0
                                || at.y >= 0.0 && at.y + at.height <= size.height + 1.0),
                        "{case}: {id} {at:?}"
                    );
                }
                open_more(&mut window);
                let frame =
                    Rectangle::with_size(Size::new(VIEW_WIDTH.min(size.width), size.height));
                let mut view = window.app.summary_view().expect("the summary");
                let laid = probe(&mut view, frame.size());
                assert_eq!(laid.outside(frame), [], "{case}");
                let (viewport, _) = laid.scrollables[0];
                assert!(viewport.height > 100.0, "{case}: {viewport:?}");
                drop(view);
                let back = place(&mut window, BACK_ID);
                assert_eq!(back.height, ui::BUTTON_HEIGHT, "{case}");
                assert!(
                    back.y + back.height <= size.height && back.x + back.width <= size.width - 4.0,
                    "{case}: {back:?} and its ring"
                );
                window.key(Named::End);
                assert!(offset(&mut window, SCROLL_ID) > 0.0, "{case}");
            }
        });
        languages += 1;
    }
    assert!(languages >= 4);
}

#[test]
fn the_block_and_the_summary_are_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    let text = "Vossk krelt zandri. ".repeat(80);
    let mut details = details(Some(&text));
    details.developers = vec!["pellix".into()];
    details.publishers = vec!["qorvel".into()];
    details.genres.others = vec!["ystrad".into()];
    let mut window = showing(read_of(Some(details.clone()), Some(Store::Steam)));
    window.edit(|card| card.display_title = "balatro".into());
    let data = [
        text.as_str(),
        "pellix",
        "qorvel",
        "ystrad",
        "balatro",
        "alpha",
        "game",
    ];
    let size = Size::new(420.0, 900.0);
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        let app = &window.app;
        sweep.look("the block", app.details_block(&app.cards[0]), size, &data);
        details.day = Some(Day::OnSteamSince(date(2019, 12, 10)));
        window.app.game_details.read = Some(read_of(Some(details), Some(Store::Gog)));
        let app = &window.app;
        sweep.look(
            "on Steam since",
            app.details_block(&app.cards[0]),
            size,
            &data,
        );
        window.app.game_details.more = Some("alpha".into());
        let view = window.app.summary_view().unwrap();
        sweep.look("the summary", view, size, &data);
        sweep.done();
    });
}

#[test]
fn a_game_added_by_hand_shows_what_steam_says_about_the_number_it_was_given() {
    let window = window();
    let paths = &window.app.paths;
    give_id(paths, "title", "Alpha");
    let record = json!({"summary": SHORT});
    save(paths, "steam", "570", "en", record);
    let before = read(paths, &asked(&window.app));
    assert_eq!((before.store, before.shown.details), (None, None));
    let entry = library::Entry {
        app_id: library::AppId::parse("570"),
        ..library::Entry::default()
    };
    library::put(paths, "alpha", Some(&entry)).unwrap();
    let after = read(paths, &asked(&window.app));
    assert_eq!(after.store, Some(Store::Steam));
    assert_eq!(after.shown.links.store.as_deref(), Some(STORE));
    let details = after.shown.details.unwrap();
    assert_eq!(details.summary.as_deref(), Some(SHORT));
}

/// Alpha's read with the rest of it from step 5 of plan 0100.
fn rated(rating: Option<Rating>) -> Read {
    Read {
        rating,
        protondb: Some("https://www.protondb.com/app/570".into()),
        ..steam(SHORT)
    }
}

fn warned(names: &[&str]) -> Option<AntiCheat> {
    Some(AntiCheat {
        status: details::AntiCheatStatus::Broken,
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        url: "https://areweanticheatyet.com/".into(),
    })
}

/// Lookups were said yes to.
fn allow(window: &mut Window) {
    window.app.set_lookup(library::Details {
        lookup: Some(true),
        strip_done: true,
    });
}

#[test]
fn the_rating_row_says_what_protondb_did() {
    let tiers = [
        Tier::Platinum,
        Tier::Gold,
        Tier::Silver,
        Tier::Bronze,
        Tier::Borked,
    ];
    let words = ["Platinum", "Gold", "Silver", "Bronze", "Borked"];
    for (tier, word) in tiers.into_iter().zip(words) {
        let window = showing(rated(Some(Rating::Rated {
            tier,
            recent: Some(tier),
            reports: 1,
        })));
        let texts = shown_in(&window);
        assert_eq!(beside(&texts, "ProtonDB").as_deref(), Some(word));
        assert_eq!(beside(&texts, word).as_deref(), Some("1 report"));
    }
    let rating = |recent, reports| Rating::Rated {
        tier: Tier::Gold,
        recent,
        reports,
    };
    for (rating, wanted) in [
        (
            rating(Some(Tier::Platinum), 1234),
            Some("Gold, lately Platinum"),
        ),
        (rating(None, 2), Some("Gold")),
        (
            Rating::Pending { reports: 3 },
            Some("Not enough reports yet"),
        ),
        (Rating::NoReports, Some("No reports")),
        (Rating::OtherTier, None),
    ] {
        let window = showing(rated(Some(rating)));
        let texts = shown_in(&window);
        // The link has the same word, after the row's.
        let count = texts.iter().filter(|text| *text == "ProtonDB").count();
        assert_eq!(count, 1 + usize::from(wanted.is_some()), "{rating:?}");
        if wanted.is_some() {
            assert_eq!(beside(&texts, "ProtonDB").as_deref(), wanted, "{rating:?}");
        }
    }
    let texts = shown_in(&showing(rated(Some(rating(Some(Tier::Platinum), 1234)))));
    assert!(
        texts.iter().any(|text| text == "1,234 reports"),
        "{texts:?}"
    );
    // Nothing asked yet.
    let texts = shown_in(&showing(rated(None)));
    assert_eq!(texts.iter().filter(|text| *text == "ProtonDB").count(), 1);
}

#[test]
fn each_tiers_mark_is_told_from_the_others_in_every_theme() {
    for preset in crate::theme::PRESETS {
        let palette = preset.palette;
        let good = tier_color(Tier::Platinum, palette);
        let fair = tier_color(Tier::Silver, palette);
        let bad = tier_color(Tier::Borked, palette);
        assert_eq!(good, tier_color(Tier::Gold, palette));
        assert_eq!(fair, tier_color(Tier::Bronze, palette));
        assert!(good != fair && fair != bad && good != bad, "{}", preset.id);
    }
}

#[test]
fn the_anti_cheat_row_needs_a_yes_and_names_what_it_has() {
    let read = Read {
        anticheat: warned(&["Easy Anti-Cheat", "BattlEye"]),
        ..rated(None)
    };
    let mut window = showing(read.clone());
    assert!(!shown_in(&window).contains(&"Anti-cheat".to_owned()));
    allow(&mut window);
    assert_eq!(
        beside(&shown_in(&window), "Anti-cheat").as_deref(),
        Some("Doesn't work on Linux (Easy Anti-Cheat, BattlEye)")
    );
    let unnamed = Read {
        anticheat: warned(&[]),
        ..read
    };
    let mut window = showing(unnamed);
    allow(&mut window);
    let texts = shown_in(&window);
    assert_eq!(
        beside(&texts, "Anti-cheat").as_deref(),
        Some("Doesn't work on Linux")
    );
}

#[test]
fn the_number_someone_gave_is_named_by_its_title() {
    let app_id = AppId::parse("620").unwrap();
    for (title, line) in [
        (Some("Portal 2"), "For Portal 2 on Steam, set by you"),
        (None, "For 620 on Steam, set by you"),
    ] {
        let window = showing(Read {
            given: Some(Given {
                app_id,
                title: title.map(str::to_owned),
            }),
            ..rated(None)
        });
        assert!(
            shown_in(&window).iter().any(|text| text == line),
            "{title:?}"
        );
    }
}

#[test]
fn a_read_takes_the_rating_the_list_and_the_number() {
    let window = window();
    let paths = &window.app.paths;
    lay_down(paths, "alpha", "");
    let request = asked(&window.app);
    let before = read(paths, &request);
    assert_eq!((before.rating, &before.anticheat), (None, &None));
    let search = before.protondb.unwrap();
    assert!(search.contains("search?q=alpha"), "{search}");

    let entry = library::Entry {
        app_id: AppId::parse("570"),
        ..library::Entry::default()
    };
    library::put(paths, "alpha", Some(&entry)).unwrap();
    save(
        paths,
        "steam",
        "570",
        "en",
        json!({"titles": ["Dota 2"], "summary": SHORT}),
    );
    save_rating(paths, 570, json!("no-reports"));
    anticheat_list(
        paths,
        json!([{"name": "Dota", "status": "Denied", "steam": 570}]),
    );
    let after = read(paths, &request);
    assert_eq!(after.rating, Some(Rating::NoReports));
    assert_eq!(
        after.protondb.as_deref(),
        Some("https://www.protondb.com/app/570")
    );
    assert_eq!(
        after.anticheat.unwrap().status,
        details::AntiCheatStatus::Denied
    );
    assert_eq!(after.given.unwrap().title.as_deref(), Some("Dota 2"));

    // A Mac has the number and its details, and nothing about Linux.
    let mac = read(
        paths,
        &Request {
            capabilities: Capabilities::MACOS,
            ..request.clone()
        },
    );
    assert_eq!(
        (mac.rating, mac.protondb, mac.anticheat),
        (None, None, None)
    );
    assert!(mac.given.is_some() && mac.shown.details.is_some());
    // And a native game on Steam gets no rating.
    give_id(paths, "app_id", "570");
    let native = read(
        paths,
        &Request {
            platform: Some(Platform::Native),
            ..request
        },
    );
    assert_eq!((native.rating, native.protondb), (None, None));
}

#[test]
fn the_keyboard_and_the_controller_take_the_new_buttons_in_order() {
    let read = Read {
        anticheat: warned(&["BattlEye"]),
        ..rated(None)
    };
    let mut window = showing(read.clone());
    allow(&mut window);
    OPENED.with_borrow_mut(Vec::clear);
    for (spot, url) in [
        (Spot::AntiCheat, "https://areweanticheatyet.com/"),
        (Spot::ProtonDb, "https://www.protondb.com/app/570"),
    ] {
        window.go(spot);
        window.confirm();
        assert_eq!(OPENED.take(), [url]);
    }
    let mut window = showing(read);
    allow(&mut window);
    focus_on(&mut window, ANTICHEAT_ID);
    for id in [STORE_PAGE_ID, PROTONDB_ID, WIKI_ID] {
        window.key(Named::Tab);
        assert_eq!(window.focused(), [Id::new(id)]);
    }
    for (id, url) in [
        (ANTICHEAT_ID, "https://areweanticheatyet.com/"),
        (PROTONDB_ID, "https://www.protondb.com/app/570"),
    ] {
        focus_on(&mut window, id);
        window.key(Named::Enter);
        assert_eq!(OPENED.take(), [url]);
    }
}

#[test]
fn the_rows_fit_the_smallest_windows_in_every_language() {
    let long = "An Exceedingly Long Title: Unbreakablesubtitlethatgoesonandonandonforever";
    let ratings = [
        Rating::Rated {
            tier: Tier::Platinum,
            recent: Some(Tier::Bronze),
            reports: 1_234_567,
        },
        Rating::Pending { reports: 2 },
        Rating::NoReports,
    ];
    for language in wineo_l10n::listed() {
        wineo_l10n::with_language(language.tag, || {
            for rating in ratings {
                let mut window = showing(Read {
                    anticheat: warned(&[
                        "Easy Anti-Cheat",
                        "BattlEye",
                        "Unbreakableanticheatnamethatgoesonandon",
                    ]),
                    given: Some(Given {
                        app_id: AppId::parse("4294967295").unwrap(),
                        title: Some(long.into()),
                    }),
                    ..rated(Some(rating))
                });
                window.app.window_size = Size::new(400.0, 600.0);
                allow(&mut window);
                let width = window.app.details_width();
                let size = Size::new(width, 2000.0);
                let frame = Rectangle::with_size(size);
                let case = format!("{} {rating:?}", language.tag);
                // The clamped summary isn't one `shown` can measure.
                window.app.game_details.read.as_mut().unwrap().shown.details = None;
                let app = &window.app;
                let mut block = app.details_block(&app.cards[0]);
                assert_eq!(probe(&mut block, size).outside(frame), [], "{case}");
                for text in crate::layout_probe::shown(block, size) {
                    // The space a line ends with counts too.
                    assert!(text.line <= text.bounds.width + 4.0, "{case}: {text:?}");
                }
            }
        });
    }
}

#[test]
fn the_rows_are_all_from_catalogs() {
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = crate::language::sweep::Sweep::default();
        let data = ["alpha", "vossk", "balatro"];
        for rating in [
            Rating::Rated {
                tier: Tier::Gold,
                recent: Some(Tier::Borked),
                reports: 3,
            },
            Rating::Pending { reports: 2 },
            Rating::NoReports,
        ] {
            for names in [&["vossk"][..], &[]] {
                let mut window = showing(Read {
                    anticheat: warned(names),
                    given: Some(Given {
                        app_id: AppId::parse("620").unwrap(),
                        title: Some("balatro".into()),
                    }),
                    ..rated(Some(rating))
                });
                allow(&mut window);
                window.app.game_details.read.as_mut().unwrap().shown.details = None;
                let app = &window.app;
                let block = app.details_block(&app.cards[0]);
                sweep.look("the rows", block, Size::new(420.0, 900.0), &data);
            }
        }
        sweep.done();
    });
}

#[test]
fn a_new_list_has_the_panel_read_again() {
    let mut window = showing(rated(None));
    allow(&mut window);
    let before = window.app.game_details.generation;
    let _ = window
        .app
        .update(Message::Lookup(crate::game_lookup::Event::Turned));
    assert!(window.app.game_details.generation > before);
}
