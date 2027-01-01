//! The Game details section: the switch, and what it says of the work.

use wineo_core::details::{Progress, Source, Waiting, Why};
use wineo_core::library::{self, Details};
use wineo_core::text::{Message as CoreMessage, Text};

use super::custom_themes::texts;
use super::*;
use crate::game_lookup::Status;

fn save(paths: &Paths, page: &Page) -> load::Report {
    let form = &global_editor(page).form;
    load::save_global_page(paths, &form.edits(), form.library_edits(), None).unwrap()
}

fn saved(paths: &Paths) -> Details {
    library::load(paths).details
}

fn answered(lookup: Option<bool>, strip_done: bool) -> Details {
    Details { lookup, strip_done }
}

fn draft(page: &Page) -> Option<bool> {
    global_editor(page).form.draft.details_lookup
}

#[test]
fn the_switch_saves_an_answer_and_a_yes_needs_no_strip() {
    let (_root, paths) = setup();
    let mut page = global_page(&paths);
    assert_eq!(draft(&page), None);
    let _ = page.update(&paths, Event::GlobalLookup(true));
    assert_eq!(page.changes(), 1);
    assert_eq!(saved(&paths), answered(None, false), "only Save saves it");
    // Turned back off there's nothing to save, and no answer either.
    let _ = page.update(&paths, Event::GlobalLookup(false));
    assert!(!page.is_dirty());
    assert!(save(&paths, &page).failed.is_none());
    assert!(!paths.library_file().exists());

    let _ = page.update(&paths, Event::GlobalLookup(true));
    assert!(save(&paths, &page).failed.is_none());
    assert_eq!(saved(&paths), answered(Some(true), true));
    let mut page = global_page(&paths);
    assert_eq!(draft(&page), Some(true));
    let _ = page.update(&paths, Event::GlobalLookup(false));
    let _ = page.update(&paths, Event::Revert);
    assert_eq!(draft(&page), Some(true));
    let _ = page.update(&paths, Event::GlobalLookup(false));
    assert!(save(&paths, &page).failed.is_none());
    assert_eq!(saved(&paths), answered(Some(false), true));
}

#[test]
fn an_answer_from_the_library_keeps_the_pages_other_edits() {
    let (_root, paths) = setup();
    let mut page = global_page(&paths);
    let _ = page.update(&paths, Event::GlobalSwitch(Switch::Gamemode, true));
    library::set_details_lookup(&paths, true).unwrap();
    let sequence = start_check(&mut page);
    let _ = page.update(
        &paths,
        Event::Checked(1, sequence, Texts::read_global(&paths)),
    );
    assert!(page.loading() && !page.changed_on_disk);
    let _ = page.update(&paths, Event::Loaded(1, load::snapshot_global(&paths)));
    assert_eq!(draft(&page), Some(true));
    assert_eq!(page.changes(), 1);
}

#[test]
fn an_answer_from_elsewhere_is_a_change_to_the_library() {
    let (_root, paths) = setup();
    let before = Texts::read_global(&paths);
    library::set_details_lookup(&paths, true).unwrap();
    let after = Texts::read_global(&paths);
    assert_eq!(ChangedFile::between(&before, &after), ChangedFile::Library);
}

#[test]
fn a_refused_save_says_so() {
    let (_root, paths) = setup();
    let mut page = global_page(&paths);
    let _ = page.update(&paths, Event::GlobalLookup(true));
    fs::create_dir_all(paths.library_file().parent().unwrap()).unwrap();
    fs::write(paths.library_file(), "[details\nbroken").unwrap();
    let report = save(&paths, &page);
    assert!(report.failed.is_some() && report.checkup);
}

#[test]
fn a_portable_folder_locks_it() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::select(
        move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())),
        Some(&root.path().join("portable")),
    )
    .unwrap();
    let mut page = global_page(&paths);
    let _ = page.update(&paths, Event::GlobalLookup(true));
    assert!(!page.is_dirty());
    let app = open_global_app(&paths);
    let shown = texts(&app, &paths);
    let at = shown.iter().position(|text| text == "Look up game details");
    let note = shown[at.unwrap() + 1..]
        .iter()
        .find(|text| !text.is_empty());
    assert_eq!(note.unwrap(), "Not used in a portable folder.");

    let (_root, other) = setup();
    for (paths, takes_focus) in [(&paths, false), (&other, true)] {
        let page = global_page(paths);
        let view = page.view(paths, crate::theme::Palette::DARK);
        let mut laid = crate::layout_probe::lay_out(view, iced::Size::new(900.0, 4000.0));
        let switch = iced::widget::Id::new("settings-lookup");
        laid.run(Box::new(
            iced::advanced::widget::operation::focusable::focus::<()>(switch),
        ));
        assert_eq!(!laid.focused().is_empty(), takes_focus);
    }
}

#[test]
fn the_app_follows_what_the_page_saved() {
    let (_root, paths) = setup();
    write(&paths, &format!("{GAME}\ngog_id = \"7\"\n"));
    let mut app = open_global_app(&paths);
    let reload = |app: &mut App| {
        let generation = app.settings.as_ref().unwrap().generation;
        let snapshot = load::snapshot_global(&paths);
        let page = app.settings.as_mut().unwrap();
        let _ = page.reload(&paths, Mode::Replace);
        let _ = app.update(Message::Settings(Event::Loaded(generation, snapshot)));
    };
    library::set_details_lookup_quietly(&paths, true).unwrap();
    reload(&mut app);
    assert_eq!(app.lookup.saved(), answered(Some(true), true));
    library::set_details_lookup_quietly(&paths, false).unwrap();
    reload(&mut app);
    assert_eq!(app.lookup.saved(), answered(Some(false), true));
}

#[test]
fn a_reload_from_before_the_page_saved_doesnt_take_the_answer_back() {
    let (_root, paths) = setup();
    library::set_details_lookup_quietly(&paths, true).unwrap();
    let mut app = open_global_app(&paths);
    assert_eq!(app.lookup.saved().lookup, Some(true));
    let mut stale = Vec::new();
    crate::test_tasks::each_action(app.reload_library(), |action| {
        if let iced_runtime::Action::Output(message) = action {
            stale.push(message);
        }
    });
    library::set_details_lookup_quietly(&paths, false).unwrap();
    let generation = app.settings.as_ref().unwrap().generation;
    let snapshot = load::snapshot_global(&paths);
    let _ = app.settings.as_mut().unwrap().reload(&paths, Mode::Replace);
    let _ = app.update(Message::Settings(Event::Loaded(generation, snapshot)));
    assert_eq!(app.lookup.saved().lookup, Some(false));
    for message in stale {
        let _ = app.update(message);
    }
    assert_eq!(app.lookup.saved().lookup, Some(false));
}

#[test]
fn the_section_says_what_goes_where_and_how_far_it_is() {
    let (_root, paths) = setup();
    let mut app = open_global_app(&paths);
    let shown = texts(&app, &paths);
    let note = shown
        .iter()
        .find(|text| text.contains("ProtonDB"))
        .expect("what's sent where");
    for part in [
        "GOG or Epic game's Steam numbers",
        "GitHub, with nothing about",
    ] {
        assert!(note.contains(part), "{note}");
    }
    let quiet = shown.len();

    let until = "2027-01-15T12:00:00Z".parse().unwrap();
    app.settings.as_mut().unwrap().lookup = Status {
        progress: Some(Progress {
            tried: 212,
            total: 300,
        }),
        waiting: vec![
            Waiting {
                source: Source::Steam,
                why: Why::SlowDown,
                until,
            },
            Waiting {
                source: Source::GamesDb,
                why: Why::NoConnection,
                until,
            },
        ],
        stuck: None,
    };
    let shown = texts(&app, &paths);
    assert_eq!(shown.len(), quiet + 3);
    assert!(shown.iter().any(|text| text == "212 of 300 games"));
    assert!(
        shown
            .iter()
            .any(|text| text.starts_with("Steam asked wineo"))
    );
    assert!(shown.iter().any(|text| text.starts_with("GOG can't be")));

    app.settings.as_mut().unwrap().lookup = Status {
        stuck: Some(CoreMessage::from(Text::plain("the disk is full"))),
        ..Status::default()
    };
    let shown = texts(&app, &paths);
    assert!(
        shown
            .iter()
            .any(|text| text == "Looking up stopped until wineo restarts: the disk is full.")
    );
}

#[test]
fn the_section_fits_a_small_window_in_every_language() {
    let (_root, paths) = setup();
    let mut page = global_page(&paths);
    let until = "2027-01-15T12:00:00Z".parse().unwrap();
    page.lookup = Status {
        progress: Some(Progress {
            tried: 1999,
            total: 2000,
        }),
        waiting: vec![Waiting {
            source: Source::GamesDb,
            why: Why::SlowDown,
            until,
        }],
        stuck: Some(CoreMessage::from(Text::plain("the disk is full"))),
    };
    for tag in ["en-US", "en-GB", "en-x-pirate", "en-x-engwish", "en-x-bard"] {
        wineo_l10n::with_language(tag, || {
            for width in [400.0, 500.0] {
                let view = page.view(&paths, crate::theme::Palette::DARK);
                let shown = crate::layout_probe::shown(view, iced::Size::new(width, 4000.0));
                let at = |words: &str| shown.iter().position(|shown| shown.text == words).unwrap();
                let first = at(&tr!("settings-section-details"));
                let section = &shown[first..at(&tr!("settings-section-retroarch"))];
                assert_eq!(section.len(), 6, "{tag}: {section:?}");
                for one in section {
                    assert!(
                        one.bounds.x + one.bounds.width <= width
                            && one.line <= one.bounds.width + 0.5,
                        "{tag} {width}: {one:?}"
                    );
                }
            }
        });
    }
}
