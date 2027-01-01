use std::fs;

use serde_json::{Value, json};
use wineo_core::paths::Paths;
use wineo_core::runtime::State;
use wineo_l10n::with_language;

use super::*;
use crate::filter_control::tests::open_filters;
use crate::filter_control::{Event, button_label};
use crate::language::Saying;
use crate::library::load_library;
use crate::pad::Raw;
use crate::panel_buttons::tests::{Window, window};
use crate::panel_details::tests::save;
use crate::tests::card;

pub(crate) const LANGUAGES: [&str; 5] =
    ["en-US", "en-GB", "en-x-pirate", "en-x-engwish", "en-x-bard"];
pub(crate) const RPG: Option<Genre> = Some(Genre::Rpg);
pub(crate) const ACTION: Option<Genre> = Some(Genre::Action);

/// Steam's numbers for those two tags.
fn tags(tags: &[u32]) -> Value {
    json!({ "tags": tags })
}
const STEAM_ACTION: u32 = 19;
const STEAM_RPG: u32 = 122;

fn boot() -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    (root, App::boot(paths).0)
}

fn add(paths: &Paths, name: &str, kind: &str) {
    let config = paths.environment_config(name);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, format!("schema_version = 1\n{kind}\n")).unwrap();
}

fn steam(id: u32) -> String {
    format!("kind = 'proxied'\nlauncher = 'steam'\napp_id = '{id}'")
}

fn gog(id: u32) -> String {
    format!("prefix = '/games/{id}'\nrunner = 'wine'\narch = 'win64'\ngog_id = '{id}'")
}

/// Three Steam games on disk and on screen, with nothing saved about them.
fn on_disk() -> (tempfile::TempDir, App) {
    let (root, mut app) = boot();
    for (name, id) in [("one", 1), ("two", 2), ("three", 3)] {
        add(&app.paths, name, &steam(id));
    }
    let cards = load_library(&app.paths).map_err(|error| Saying::top_of(&error));
    let _ = app.update(Message::Loaded(cards));
    (root, app)
}

/// What the app's own timer does.
fn rescan(app: &mut App) {
    let scan = crate::rescan::read(&app.paths, &app.shown, false, None);
    let scan = app.shown.current(scan);
    if let Some(changes) = app.shown.changes(scan, jiff::Timestamp::now()) {
        let _ = app.update(Message::Rescanned(Box::new(changes)));
    }
}

/// An app showing games with these genres.
pub(crate) fn with(games: &[(&str, &[Genre])]) -> (tempfile::TempDir, App) {
    let (root, mut app) = boot();
    let cards = games.iter().map(|(name, genres)| {
        let mut card = card(name, State::Inactive, 0);
        card.genres = genres.to_vec();
        card
    });
    let _ = app.update(Message::Loaded(Ok(cards.collect())));
    (root, app)
}

pub(crate) const GAMES: [(&str, &[Genre]); 4] = [
    ("both", &[Genre::Action, Genre::Rpg]),
    ("fight", &[Genre::Action]),
    ("nothing", &[]),
    ("quest", &[Genre::Rpg]),
];

fn press(app: &mut App, event: Event) {
    let _ = app.update(Message::Filter(event));
}

fn names(app: &App) -> Vec<&str> {
    app.filtered()
        .iter()
        .map(|card| card.name.as_str())
        .collect()
}

fn give(app: &mut App, name: &str, genres: &[Genre]) {
    let mut cards = app.cards.clone();
    let card = cards.iter_mut().find(|card| card.name == name).unwrap();
    card.genres = genres.to_vec();
    app.merge(cards);
}

#[test]
fn any_picked_genre_lets_a_game_in_and_any_excluded_one_keeps_it_out() {
    let (_root, mut app) = with(&GAMES);
    press(&mut app, Event::ToggleGenre(RPG));
    assert_eq!(names(&app), ["both", "quest"]);
    press(&mut app, Event::ToggleGenre(ACTION));
    assert_eq!(names(&app), ["both", "fight", "quest"]);
    press(&mut app, Event::ToggleGenre(None));
    assert_eq!(names(&app), ["both", "fight", "nothing", "quest"]);
    assert_eq!(app.filters.active(), 3);

    press(&mut app, Event::Clear);
    assert_eq!(app.filters.active(), 0);
    press(&mut app, Event::ExcludeGenre(ACTION));
    assert_eq!(names(&app), ["nothing", "quest"]);
    press(&mut app, Event::ExcludeGenre(None));
    assert_eq!(names(&app), ["quest"]);
    assert_eq!(app.filters.active(), 2);
    // A press on an excluded one turns it off, as with tags.
    press(&mut app, Event::ToggleGenre(ACTION));
    assert_eq!(names(&app), ["both", "fight", "quest"]);
    press(&mut app, Event::Clear);
    assert_eq!(names(&app).len(), 4);
}

#[test]
fn one_genre_from_steam_in_two_languages_and_from_gamesdb_is_one_entry() {
    let (_root, mut app) = boot();
    add(&app.paths, "english", &steam(1));
    add(&app.paths, "german", &steam(2));
    add(&app.paths, "gog", &gog(3));
    save(&app.paths, "steam", "1", "en", tags(&[STEAM_RPG]));
    save(&app.paths, "steam", "2", "de", tags(&[STEAM_RPG]));
    let named = json!({"genres": [{"id": null, "name": "Role-playing (RPG)"}]});
    save(&app.paths, "gog", "3", "en", named);
    let _ = app.update(Message::Loaded(Ok(load_library(&app.paths).unwrap())));
    assert_eq!(app.offered().genres, [RPG, None]);
    press(&mut app, Event::ToggleGenre(RPG));
    assert_eq!(names(&app), ["english", "german", "gog"]);
}

#[test]
fn another_language_renames_and_sorts_genres_and_leaves_a_preset_as_it_was() {
    let genres: [(&str, &[Genre]); 2] = [
        ("one", &[Genre::Rpg, Genre::Strategy]),
        ("two", &[Genre::Shooter]),
    ];
    let (_root, mut app) = with(&genres);
    press(&mut app, Event::ToggleGenre(RPG));
    press(&mut app, Event::ExcludeGenre(Some(Genre::Shooter)));
    let preset =
        |app: &App| crate::presets::preset_of(app.query, &app.filters, app.group, app.layout);
    let (before, label_before) = (preset(&app), label(RPG));
    let english: Vec<String> = app.offered().genres.into_iter().map(label).collect();
    assert_eq!(english, ["Role-playing", "Shooter", "Strategy", "No genre"]);
    with_language("en-x-engwish", || {
        let _ = app.resorted();
        assert_ne!(label(RPG), label_before);
        assert_eq!(preset(&app), before);
        let offered: Vec<String> = app.offered().genres.into_iter().map(label).collect();
        assert_eq!(offered.len(), 4);
        // R reads as W there, which moves it past the other two.
        assert_eq!(offered[2], label(RPG), "{offered:?}");
        assert!(offered[..3].is_sorted_by_key(|name| name.to_lowercase()));
    });
}

#[test]
fn what_the_terminal_saves_and_a_cleared_cache_reach_an_open_apps_filter() {
    let (_root, mut app) = on_disk();
    press(&mut app, Event::ToggleGenre(None));
    assert_eq!(names(&app), ["one", "three", "two"]);
    rescan(&mut app);
    assert_eq!(app.shown.genres().reads(), 0);

    save(&app.paths, "steam", "1", "en", tags(&[STEAM_RPG]));
    save(&app.paths, "steam", "2", "en", tags(&[STEAM_ACTION]));
    rescan(&mut app);
    assert_eq!(names(&app), ["three"]);
    assert_eq!(app.offered().genres, [ACTION, RPG, None]);
    assert_eq!(app.shown.genres().reads(), 2);

    // Only the file that changed is read again.
    save(
        &app.paths,
        "steam",
        "2",
        "de",
        tags(&[STEAM_RPG, STEAM_ACTION]),
    );
    rescan(&mut app);
    rescan(&mut app);
    assert_eq!(app.shown.genres().reads(), 3);

    fs::remove_dir_all(app.paths.details_dir()).unwrap();
    rescan(&mut app);
    assert_eq!(names(&app), ["one", "three", "two"]);
    assert_eq!(app.offered().genres, [None], "picked, so it stays");
}

/// The app's timer stops while its window isn't focused, and what it had
/// just found waits too. The reload on coming back has that and what was
/// saved in the meantime.
#[test]
fn genres_saved_while_unfocused_come_with_the_focus() {
    let (_root, mut app) = on_disk();
    let _ = app.update(app.window_event(iced::window::Event::Focused));
    press(&mut app, Event::ToggleGenre(RPG));
    save(&app.paths, "steam", "1", "en", tags(&[STEAM_RPG]));
    let scan = crate::rescan::read(&app.paths, &app.shown, false, None);
    let found = app.shown.changes(scan, jiff::Timestamp::now());
    let queued = Message::Rescanned(Box::new(found.expect("the genre is news")));
    let _ = app.update(app.window_event(iced::window::Event::Unfocused));
    let _ = app.update(queued);
    assert_eq!(names(&app), Vec::<&str>::new());
    save(&app.paths, "steam", "2", "en", tags(&[STEAM_RPG]));
    let task = app.update(app.window_event(iced::window::Event::Focused));
    let mut reloaded = Vec::new();
    crate::test_tasks::each_action(task, |action| {
        if let iced_runtime::Action::Output(message) = action {
            reloaded.push(message);
        }
    });
    for message in reloaded {
        let _ = app.update(message);
    }
    assert_eq!(names(&app), ["one", "two"]);
    assert_eq!(app.shown.genres().reads(), 2);
}

#[test]
fn a_removed_games_genres_are_read_again_if_it_comes_back() {
    let (_root, mut app) = on_disk();
    save(&app.paths, "steam", "1", "en", tags(&[STEAM_RPG]));
    rescan(&mut app);
    assert_eq!(app.shown.genres().reads(), 1);
    fs::remove_file(app.paths.environment_config("one")).unwrap();
    rescan(&mut app);
    add(&app.paths, "one", &steam(1));
    rescan(&mut app);
    assert_eq!(app.shown.genres().reads(), 2);
    assert_eq!(app.cards[0].genres, [Genre::Rpg]);
}

/// Alpha's panel open with No genre on, in `layout`.
fn open_without_a_genre(layout: ViewLayout) -> Window {
    let mut window = window();
    let task = window.app.switch_layout(layout);
    window.run(task);
    window.send(Message::Filter(Event::ToggleGenre(None)));
    assert_eq!(window.app.selected.as_deref(), Some("alpha"));
    window
}

#[test]
fn details_arriving_for_the_open_game_leave_it_open_and_under_every_press() {
    for layout in [ViewLayout::Grid, ViewLayout::List, ViewLayout::Coverflow] {
        let mut window = open_without_a_genre(layout);
        window.edit(|card| card.genres = vec![Genre::Rpg]);
        window.send(Message::OverlayInput);
        assert_eq!(window.app.selected.as_deref(), Some("alpha"), "{layout:?}");
        assert!(
            window
                .app
                .panel_card()
                .is_some_and(|card| card.name == "alpha")
        );
        assert_eq!(names(&window.app), ["alpha", "beta", "gamma"], "{layout:?}");
        // More news about it changes nothing either.
        window.edit(|card| card.genres = vec![Genre::Action]);
        window.edit(|card| card.tags = vec!["new".into()]);
        assert_eq!(names(&window.app), ["alpha", "beta", "gamma"], "{layout:?}");
        window.confirm();
        let started = window.app.operation.as_ref().map(|work| work.name.clone());
        assert_eq!(started.as_deref(), Some("alpha"), "{layout:?}");

        // It goes once another game is selected.
        window.send(Message::Select("gamma".into()));
        assert_eq!(names(&window.app), ["beta", "gamma"], "{layout:?}");
        assert_eq!(window.app.selected.as_deref(), Some("gamma"));
        assert_eq!(window.app.filters.held, None);
        window.send(Message::Select("beta".into()));
        assert_eq!(names(&window.app), ["beta", "gamma"], "{layout:?}");
    }
}

#[test]
fn an_excluded_genre_arriving_leaves_the_open_game_too() {
    let mut window = window();
    window.send(Message::Filter(Event::ExcludeGenre(RPG)));
    window.edit(|card| card.genres = vec![Genre::Rpg]);
    assert_eq!(names(&window.app), ["alpha", "beta", "gamma"]);
    // Closing its panel isn't moving to another.
    window.send(Message::ClosePanel);
    assert_eq!(names(&window.app), ["alpha", "beta", "gamma"]);
    // Other genre filters are asked about it as it is now.
    window.send(Message::Filter(Event::ExcludeGenre(ACTION)));
    assert_eq!(names(&window.app), ["beta", "gamma"]);
}

#[test]
fn only_the_open_game_stays_and_only_from_the_genre_filters() {
    let mut window = open_without_a_genre(ViewLayout::Grid);
    give(&mut window.app, "beta", &[Genre::Rpg]);
    assert_eq!(names(&window.app), ["alpha", "gamma"]);
    window.edit(|card| card.genres = vec![Genre::Rpg]);
    assert_eq!(names(&window.app), ["alpha", "gamma"]);
    window.send(Message::Filter(Event::ToggleTag("cozy".into())));
    assert_eq!(names(&window.app), Vec::<&str>::new());

    // With its panel shut, nothing is under your hands.
    let mut window = open_without_a_genre(ViewLayout::Grid);
    window.send(Message::ClosePanel);
    window.edit(|card| card.genres = vec![Genre::Rpg]);
    assert_eq!(names(&window.app), ["beta", "gamma"]);
}

#[test]
fn a_held_game_doesnt_make_a_preset_look_changed() {
    let mut window = window();
    let text = "schema_version = 1\n\n[presets.New]\ngenres = [\"none\"]\n";
    let file = window.app.paths.library_file();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
    let saved = wineo_core::library::load(&window.app.paths);
    window.app.presets_read(crate::presets::List::of(&saved));
    open_filters(&mut window.app);
    window.send(crate::presets::preset_message(
        crate::presets::Event::Apply("New".into()),
    ));
    assert_eq!(button_label(&window.app), "Filters (New)");
    window.edit(|card| card.genres = vec![Genre::Rpg]);
    assert!(window.app.filters.held.is_some());
    assert_eq!(button_label(&window.app), "Filters (New)");
    assert_eq!(window.app.preset_to_update(), None);
}

/// As with every filter, a controller's Back closes the popup and nothing
/// else it does gets through to the games behind.
#[test]
fn a_controller_closes_the_popup_and_changes_no_genre() {
    let mut window = window();
    window.edit(|card| card.genres = vec![Genre::Rpg]);
    window.send(Message::Filter(Event::ToggleGenre(RPG)));
    open_filters(&mut window.app);
    let focused = window.focused();
    for raw in [Raw::DPadDown, Raw::South, Raw::West, Raw::North] {
        window.tap(raw);
    }
    assert_eq!(window.focused(), focused, "the arrows don't move in it");
    assert!(window.app.filter_menu && window.app.operation.is_none());
    assert_eq!(window.app.selected.as_deref(), Some("alpha"));
    window.tap(Raw::East);
    assert!(!window.app.filter_menu);
    assert_eq!(window.app.filters.genres, [RPG].into());
    assert_eq!(names(&window.app), ["alpha"]);
}
