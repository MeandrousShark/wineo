//! Import prefix's game or software choice: its start, what it marks, and
//! what the import writes for each answer.

use super::art_tests::{outputs, reviewed};
use super::*;
use crate::language::tr;
use crate::layout_probe::{bounds_at, click_at, lay_out, texts};
use crate::theme::Palette;

const SIZE: iced::Size = iced::Size::new(900.0, 720.0);

fn config_after_import(game: bool) -> String {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _calls) = reviewed(root.path());
    let _ = page.update_with_key_availability(Event::Game(game), false);
    // The choice is on Details, where Review is reached from.
    page.review = Some(
        inspect_review(
            &page.paths,
            &page.source,
            &page.name,
            &page.runner,
            false,
            "",
            None,
        )
        .unwrap(),
    );
    page.step = Step::Review;
    let task = page.update_with_key_availability(Event::Import, false);
    let finished = outputs(task)
        .into_iter()
        .any(|event| matches!(event, Event::ImportFinished(_, Ok(_))));
    assert!(finished, "the import should finish");
    std::fs::read_to_string(page.paths.environment_config("imported")).unwrap()
}

#[test]
fn the_page_starts_on_game_and_not_changed() {
    let root = tempfile::tempdir().unwrap();
    let page = Page::new(paths_for(root.path())).0;
    assert!(page.game);
    assert!(!page.dirty);
}

fn paths_for(root: &std::path::Path) -> Paths {
    let home = root.to_owned();
    Paths::from_lookup(move |key| {
        (key == "HOME").then(|| std::ffi::OsString::from(home.as_os_str()))
    })
    .unwrap()
}

#[test]
fn changing_it_marks_the_flow_changed_and_drops_a_stale_review() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _calls) = reviewed(root.path());
    let _ = page.update_with_key_availability(Event::Game(false), false);
    assert!(!page.game);
    assert!(page.dirty);
    assert!(page.review.is_none());
    assert_eq!(page.step, Step::Details);
    // Back from there asks before discarding.
    let _ = page.update_with_key_availability(Event::Back, false);
    assert!(page.discard_prompt);
}

#[test]
fn use_retained_keeps_the_answer() {
    for game in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let (mut page, _calls) = reviewed(root.path());
        page.game = game;
        page.recovery_path = Some(root.path().join("retained"));
        let _ = page.update_with_key_availability(Event::UseRetained, false);
        assert!(page.adopt);
        assert_eq!(page.game, game);
    }
}

#[test]
fn details_offers_both_answers_with_the_current_one_marked() {
    let root = tempfile::tempdir().unwrap();
    let mut page = Page::new(paths_for(root.path())).0;
    let shown = |page: &Page| texts(page.view_with_key_availability(Palette::DARK, false), SIZE);
    let found = shown(&page);
    assert!(found.contains(&"Game (selected)".to_owned()), "{found:?}");
    assert!(found.contains(&"Software".to_owned()), "{found:?}");
    let _ = page.update_with_key_availability(Event::Game(false), false);
    let found = shown(&page);
    assert!(found.contains(&"Game".to_owned()), "{found:?}");
    assert!(
        found.contains(&"Software (selected)".to_owned()),
        "{found:?}"
    );
}

/// What pressing each widget on the page publishes, by walking its layout.
fn presses(page: &Page) -> Vec<String> {
    fn walk(node: &iced::advanced::layout::Node, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        out.push(path.clone());
        for (index, child) in node.children().iter().enumerate() {
            path.push(index);
            walk(child, path, out);
            path.pop();
        }
    }
    let view = || page.view_with_key_availability(Palette::DARK, false);
    let laid = lay_out(view(), SIZE);
    let mut paths = Vec::new();
    walk(&laid.node, &mut Vec::new(), &mut paths);
    let mut found = Vec::new();
    for path in paths {
        let bounds = bounds_at(&laid.node, &path);
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            continue;
        }
        found.extend(click_at(view(), SIZE, &path));
    }
    found
}

#[test]
fn both_answers_are_pressable() {
    let root = tempfile::tempdir().unwrap();
    let page = Page::new(paths_for(root.path())).0;
    let found = presses(&page);
    assert!(found.contains(&"Game(true)".to_owned()), "{found:?}");
    assert!(found.contains(&"Game(false)".to_owned()), "{found:?}");
}

#[test]
fn review_names_the_answer() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _calls) = reviewed(root.path());
    for (game, line) in [
        (true, "Game or software: Game"),
        (false, "Game or software: Software"),
    ] {
        page.game = game;
        let found = texts(page.view_with_key_availability(Palette::DARK, false), SIZE);
        assert!(found.contains(&line.to_owned()), "{found:?}");
        // Never a bare word, which doesn't say what it answers.
        let bare = line.rsplit(": ").next().unwrap().to_owned();
        assert!(!found.contains(&bare), "{found:?}");
    }
}

#[test]
fn picking_the_answer_already_picked_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let mut page = Page::new(paths_for(root.path())).0;
    let _ = page.update_with_key_availability(Event::Game(true), false);
    assert!(!page.dirty);
    let (mut page, _calls) = reviewed(root.path());
    page.dirty = false;
    let _ = page.update_with_key_availability(Event::Game(page.game), false);
    assert!(!page.dirty);
    assert!(page.review.is_some());
    // A real change still counts.
    let _ = page.update_with_key_availability(Event::Game(!page.game), false);
    assert!(page.dirty);
    assert!(page.review.is_none());
}

#[test]
fn tab_reaches_both_answers_in_order_and_enter_picks_the_focused_one() {
    use crate::focus_button::{focusables, press};
    use iced::advanced::widget::operation::focusable;
    use iced::keyboard::{Modifiers, key::Named};

    let root = tempfile::tempdir().unwrap();
    let page = Page::new(paths_for(root.path())).0;
    let view = || page.view_with_key_availability(Palette::DARK, false);
    let mut laid = lay_out(view(), SIZE);
    let ids: Vec<Option<String>> = focusables(&mut laid);
    let at = |id: &'static str| {
        ids.iter()
            .position(|found| *found == Some(format!("{:?}", iced::widget::Id::new(id))))
    };
    let (game, software) = (at(GAME_ID), at(SOFTWARE_ID));
    assert!(game.is_some() && software.is_some(), "{ids:?}");
    assert!(game < software, "{ids:?}");
    for (id, answer) in [(GAME_ID, "Game(true)"), (SOFTWARE_ID, "Game(false)")] {
        let mut laid = lay_out(view(), SIZE);
        laid.run(Box::new(focusable::focus::<()>(iced::widget::Id::new(id))));
        let (messages, _) = press(&mut laid, Named::Enter, Modifiers::empty());
        let messages: Vec<String> = messages.iter().map(|m| format!("{m:?}")).collect();
        assert_eq!(messages, [answer], "{id}");
    }
}

#[test]
fn ctrl_enter_on_a_focused_answer_is_left_for_the_flows_submit() {
    use crate::focus_button::press;
    use iced::advanced::widget::operation::focusable;
    use iced::event::Status;
    use iced::keyboard::{Modifiers, key::Named};

    let root = tempfile::tempdir().unwrap();
    let page = Page::new(paths_for(root.path())).0;
    for id in [GAME_ID, SOFTWARE_ID] {
        let mut laid = lay_out(page.view_with_key_availability(Palette::DARK, false), SIZE);
        laid.run(Box::new(focusable::focus::<()>(iced::widget::Id::new(id))));
        let (messages, status) = press(&mut laid, Named::Enter, Modifiers::CTRL);
        // Submitting must not also pick the answer under focus.
        assert!(messages.is_empty(), "{id}: {messages:?}");
        assert_eq!(status, Status::Ignored, "{id}");
    }
}

#[test]
fn a_game_import_writes_its_tag_and_software_writes_none() {
    let game = config_after_import(true);
    assert!(game.contains("tags = [\"game\"]"), "{game}");
    let software = config_after_import(false);
    assert!(!software.contains("tags"), "{software}");
}

#[test]
fn the_prefix_flow_reads_in_pirate_english_with_one_dependency_and_two() {
    let root = tempfile::tempdir().unwrap();
    let (mut page, _calls) = reviewed(root.path());
    let shown = |page: &Page| {
        wineo_l10n::with_language("en-x-pirate", || {
            texts(page.view_with_key_availability(Palette::DARK, true), SIZE)
        })
    };
    let has = |found: &[String], line: &str| {
        assert!(
            found.iter().any(|text| text == line),
            "{line:?} in {found:?}"
        );
    };
    let review = shown(&page);
    has(&review, "Import prefix");
    has(&review, "Haulin' in imported");
    has(&review, "Game or software: Game");
    has(&review, "Runner: fake-wine -> fake-wine");
    has(&review, "Layout: Wine, win64");
    has(&review, "Haul in");

    let dependency = |name: &str| wineo_core::import::ExternalDependency {
        source: std::path::PathBuf::from(format!("/games/{name}")),
        target: std::path::PathBuf::from(format!("/prefix/{name}")),
    };
    for (count, show, line) in [
        (1, false, "Show me 1 external dependency"),
        (2, false, "Show me all 2 external dependencies"),
        (1, true, "Stow below 1 external dependency"),
        (2, true, "Stow below 2 external dependencies"),
    ] {
        page.review
            .as_mut()
            .unwrap()
            .inspection
            .external_dependencies = (0..count).map(|n| dependency(&n.to_string())).collect();
        page.show_dependencies = show;
        has(&shown(&page), line);
    }

    page.step = Step::Details;
    let details = shown(&page);
    has(&details, "Source folder");
    has(&details, "Game (picked)");
    has(&details, "Use where it sits");
    page.discard_prompt = true;
    let prompt = shown(&page);
    has(&prompt, "Toss this import?");
    has(&prompt, "Yer prefix an' name will be lost to the deep.");
    page.discard_prompt = false;
    page.step = Step::ArtFailed;
    page.error = Some("x".to_owned());
    has(&shown(&page), "Have another go at the artwork");
    page.step = Step::Finished;
    has(&shown(&page), "Hauled in the environment.");
    has(&shown(&page), "Set up yer targets");

    wineo_l10n::with_language("en-x-pirate", || {
        assert_eq!(
            tr!("flow-prefix-copied", count = 1),
            "Copied 1 file so far..."
        );
        assert_eq!(
            tr!("flow-prefix-copied", count = 250),
            "Copied 250 files so far..."
        );
    });
}
