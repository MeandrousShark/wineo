use iced::keyboard::{Key, Modifiers, key::Named};
use iced::{Point, Rectangle, Size};
use wineo_core::runtime::State;

use super::*;
use crate::app_selection::Cursor;
use crate::grid_motion::{Header, ViewLayout};
use crate::tests::card;

const WIDE: Size = Size::new(1600.0, 900.0);

fn far(geometry: &Geometry, position: f32) -> Vec<f32> {
    geometry
        .covers
        .iter()
        .map(|cover| (cover.stop as f32 - position).abs())
        .collect()
}

fn cover(geometry: &Geometry, stop: usize) -> Cover {
    *geometry
        .covers
        .iter()
        .find(|cover| cover.stop == stop)
        .unwrap_or_else(|| panic!("stop {stop} drawn"))
}

#[test]
fn the_middle_cover_is_55_percent_of_the_height_and_centered_over_its_caption() {
    let geometry = geometry(10.0, 30, WIDE);
    let middle = cover(&geometry, 10);
    assert_eq!(middle.bounds.size(), Size::new(330.0, 495.0));
    assert_eq!(middle.bounds.center_x(), WIDE.width / 2.0);
    assert_eq!((middle.scale, middle.opacity), (1.0, 1.0));
    // The cover and its caption sit together in the middle of the height.
    let block = middle.bounds.height + CAPTION;
    assert_eq!(middle.bounds.y, ((WIDE.height - block) / 2.0).round());
    assert_eq!(middle.bounds.x.fract(), 0.0);
    assert_eq!(
        geometry.caption.y,
        middle.bounds.y + middle.bounds.height + CAPTION_GAP
    );
    assert_eq!(geometry.caption.center_x(), middle.bounds.center_x());
}

#[test]
fn neighbors_step_smaller_and_darker_to_half_size_overlapping_the_ones_nearer() {
    let geometry = geometry(10.0, 30, WIDE);
    // Four each side, drawn farthest first, with the middle last.
    assert_eq!(geometry.covers.len(), 9);
    let distances = far(&geometry, 10.0);
    assert!(
        distances.windows(2).all(|pair| pair[0] >= pair[1]),
        "{distances:?}"
    );
    assert_eq!(geometry.covers.last().map(|cover| cover.stop), Some(10));
    let middle = cover(&geometry, 10);
    for step in 1..=NEIGHBORS {
        let (left, right) = (cover(&geometry, 10 - step), cover(&geometry, 10 + step));
        let (inner_left, inner_right) = (
            cover(&geometry, 10 - step + 1),
            cover(&geometry, 10 + step - 1),
        );
        assert!(right.scale < inner_right.scale, "step {step}");
        assert!(right.opacity < inner_right.opacity, "step {step}");
        assert!(right.scale >= MIN_SCALE, "step {step}");
        assert_eq!((left.scale, left.opacity), (right.scale, right.opacity));
        // Mirrored about the middle, to the pixel.
        let mirror = (middle.bounds.center_x() - left.bounds.center_x())
            - (right.bounds.center_x() - middle.bounds.center_x());
        assert!(mirror.abs() <= 1.0, "step {step}: {mirror}");
        // Each tucks under the one nearer the middle.
        assert!(right.bounds.x < inner_right.bounds.x + inner_right.bounds.width);
        assert!(left.bounds.x + left.bounds.width > inner_left.bounds.x);
        assert!((right.bounds.center_y() - middle.bounds.center_y()).abs() <= 0.5);
    }
    assert_eq!(cover(&geometry, 14).scale, MIN_SCALE);
}

#[test]
fn between_two_stops_both_are_the_same_size_and_the_far_ones_fade_out() {
    let geometry = geometry(10.5, 30, WIDE);
    let (left, right) = (cover(&geometry, 10), cover(&geometry, 11));
    assert_eq!(left.bounds.size(), right.bounds.size());
    assert!(left.scale < 1.0);
    assert!(
        (WIDE.width / 2.0 - left.bounds.center_x() - (right.bounds.center_x() - WIDE.width / 2.0))
            .abs()
            <= 1.0
    );
    // 4.5 stops out is halfway through its fade; 5.5 isn't drawn.
    let edge = cover(&geometry, 6);
    assert!((edge.opacity - (1.0 - STEP_DIM * 4.0) * 0.5).abs() < 1e-4);
    assert!(geometry.covers.iter().all(|cover| cover.stop != 5));
    assert!(geometry.covers.iter().all(|cover| cover.stop != 16));
    // The draw order still runs from the farthest in.
    let distances = far(&geometry, 10.5);
    assert!(
        distances.windows(2).all(|pair| pair[0] >= pair[1]),
        "{distances:?}"
    );
}

#[test]
fn a_cover_moves_smoothly_as_the_position_moves() {
    let mut last = cover(&geometry(10.0, 30, WIDE), 11).bounds;
    for tenth in 1..=10 {
        let position = 10.0 + tenth as f32 / 10.0;
        let now = cover(&geometry(position, 30, WIDE), 11).bounds;
        assert!(now.center_x() <= last.center_x(), "{position}");
        assert!(last.center_x() - now.center_x() < 100.0, "{position}");
        assert!(now.width >= last.width, "{position}");
        last = now;
    }
    // Arriving in the middle, it's the middle cover.
    assert_eq!(last, cover(&geometry(11.0, 30, WIDE), 11).bounds);
}

#[test]
fn at_the_ends_one_side_is_empty() {
    let first = geometry(0.0, 30, WIDE);
    assert_eq!(first.covers.len(), NEIGHBORS + 1);
    assert!(first.covers.iter().all(|cover| cover.stop <= NEIGHBORS));
    assert_eq!(cover(&first, 0).bounds.center_x(), WIDE.width / 2.0);
    let last = geometry(29.0, 30, WIDE);
    assert_eq!(last.covers.len(), NEIGHBORS + 1);
    assert!(last.covers.iter().all(|cover| cover.stop >= 29 - NEIGHBORS));
}

#[test]
fn one_game_is_the_middle_alone_and_none_draws_nothing() {
    let one = geometry(0.0, 1, WIDE);
    assert_eq!(one.covers.len(), 1);
    assert_eq!(cover(&one, 0).scale, 1.0);
    assert_eq!(cover(&one, 0).bounds.center_x(), WIDE.width / 2.0);
    assert!(geometry(0.0, 0, WIDE).covers.is_empty());
}

#[test]
fn the_strip_scales_with_the_window_and_narrow_windows_clamp_by_width() {
    // A bigger window, a bigger cover.
    assert!(middle_size(Size::new(2560.0, 1400.0)).height > middle_size(WIDE).height);
    // A short window keeps the grid's usual poster.
    let floor = GridLayout::default().poster_height();
    assert_eq!(middle_size(Size::new(1600.0, 400.0)).height, floor);
    // Narrow, the width clamp holds it to 40% of the strip's width...
    let narrow = Size::new(500.0, 900.0);
    assert_eq!(middle_size(narrow).width, 200.0);
    // ...and wins over the poster floor in a very narrow one.
    let tiny = Size::new(300.0, 900.0);
    assert_eq!(middle_size(tiny), Size::new(120.0, 180.0));
    assert!(middle_size(tiny).height < floor);
    // Never taller than leaves room for the caption.
    let short = Size::new(1600.0, 280.0);
    assert!(middle_size(short).height + CAPTION <= short.height);
}

#[test]
fn a_page_is_the_covers_on_screen() {
    assert_eq!(on_screen(WIDE), 9);
    // A narrow strip shows fewer, and always the middle one.
    let narrow = on_screen(Size::new(500.0, 900.0));
    assert!((1..9).contains(&narrow), "{narrow}");
    assert_eq!(on_screen(Size::new(10.0, 10.0)) % 2, 1);
}

#[test]
fn the_large_cover_decodes_in_steps_and_only_past_the_grid_poster() {
    assert_eq!(cover_height(400.0), None);
    assert_eq!(cover_height(480.0), None);
    assert_eq!(cover_height(481.0), Some(720));
    assert_eq!(cover_height(720.0), Some(720));
    assert_eq!(cover_height(1000.0), Some(1200));
    assert_eq!(cover_height(4000.0), Some(1440));
}

#[test]
fn the_area_leaves_the_docked_panel_its_room() {
    let bounds = Rectangle::new(Point::new(10.0, 20.0), Size::new(1500.0, 700.0));
    assert_eq!(area(bounds, false), bounds);
    assert_eq!(
        area(bounds, true),
        Rectangle::new(
            Point::new(10.0, 20.0),
            Size::new(1500.0 - DOCK_WIDTH, 700.0)
        )
    );
}

fn tag(name: &str) -> SectionKey {
    SectionKey::Tag(name.to_owned())
}

fn header(name: &str, count: usize, collapsed: bool, at: usize) -> Header {
    Header {
        key: tag(name),
        count,
        collapsed,
        at,
    }
}

/// a: open with two games, b: collapsed with three, c: open with two.
fn strip_places() -> Places {
    let ids = ["a-0", "a-1", "c-0", "c-1"]
        .into_iter()
        .map(|name| SlotId::new(tag(&name[..1]), name))
        .collect();
    let headers = vec![
        header("a", 2, false, 0),
        header("b", 3, true, 2),
        header("c", 2, false, 2),
    ];
    Places::strip(
        ids,
        headers,
        &[Some(0), Some(7), Some(4)],
        GridLayout::default(),
    )
}

#[test]
fn the_strip_is_one_row_with_a_stop_for_each_card_and_collapsed_section() {
    let places = strip_places();
    assert_eq!(
        places.strip,
        vec![
            Stop::Card(0),
            Stop::Card(1),
            Stop::Collapsed {
                header: 1,
                first: Some(7)
            },
            Stop::Card(2),
            Stop::Card(3),
        ]
    );
    let xs: Vec<f32> = places.slots.iter().map(|slot| slot.x).collect();
    assert_eq!(xs, [0.0, 1.0, 3.0, 4.0]);
    assert!(places.slots.iter().all(|slot| slot.y == 0.0));
    let starts: Vec<f32> = places.headers.iter().map(|place| place.slot.x).collect();
    assert_eq!(starts, [0.0, 2.0, 3.0]);
    assert_eq!(places.mode, ViewLayout::Coverflow);
}

#[test]
fn left_and_right_move_one_stop_and_stop_at_the_ends() {
    let places = strip_places();
    assert_eq!(walk(&places, None, Direction::Right), Some(0));
    assert_eq!(walk(&places, Some(1), Direction::Right), Some(2));
    assert_eq!(walk(&places, Some(2), Direction::Right), Some(3));
    assert_eq!(walk(&places, Some(4), Direction::Right), Some(4));
    assert_eq!(walk(&places, Some(0), Direction::Left), Some(0));
    assert_eq!(walk(&places, Some(3), Direction::Left), Some(2));
}

#[test]
fn up_and_down_jump_to_the_first_stop_of_the_next_or_previous_section() {
    let places = strip_places();
    assert_eq!(walk(&places, Some(1), Direction::Down), Some(2));
    assert_eq!(walk(&places, Some(2), Direction::Down), Some(3));
    assert_eq!(walk(&places, Some(4), Direction::Down), Some(4));
    assert_eq!(walk(&places, Some(4), Direction::Up), Some(2));
    assert_eq!(walk(&places, Some(2), Direction::Up), Some(0));
    assert_eq!(walk(&places, Some(1), Direction::Up), Some(1));
    // Ungrouped, they do nothing.
    let flat = Places::strip(
        vec![SlotId::from("x"), SlotId::from("y")],
        Vec::new(),
        &[],
        GridLayout::default(),
    );
    assert_eq!(walk(&flat, Some(1), Direction::Up), Some(1));
    assert_eq!(walk(&flat, Some(0), Direction::Down), Some(0));
    assert_eq!(walk(&Places::default(), None, Direction::Down), None);
}

#[test]
fn a_page_moves_by_the_covers_given_and_stops_at_the_ends() {
    let places = strip_places();
    assert_eq!(page(&places, Some(0), Direction::Down, 3), Some(3));
    assert_eq!(page(&places, Some(3), Direction::Down, 3), Some(4));
    assert_eq!(page(&places, Some(3), Direction::Up, 2), Some(1));
    assert_eq!(page(&places, Some(1), Direction::Up, 9), Some(0));
    assert_eq!(page(&places, None, Direction::Down, 9), Some(0));
}

fn boot() -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = wineo_core::paths::Paths::from_lookup(move |key| {
        (key == "HOME").then(|| home.as_os_str().to_owned())
    })
    .unwrap();
    let mut app = App::boot(paths).0;
    // Moves snap, so the tests of what the strip shows and does see it at
    // rest; the motion tests turn full motion back on.
    app.motion.system_reduced = true;
    (root, app)
}

/// Three tag sections of six games each, a, b, and c, in coverflow.
fn sectioned() -> (tempfile::TempDir, App) {
    let (root, mut app) = boot();
    app.group = wineo_core::library::GroupBy::Tag;
    let cards = ["a", "b", "c"]
        .into_iter()
        .flat_map(|tag| {
            (0..6).map(move |index| {
                let mut card = card(&format!("{tag}-{index}"), State::Inactive, 0);
                card.tags = vec![tag.to_owned()];
                card
            })
        })
        .collect();
    let _ = app.update(Message::Loaded(Ok(cards)));
    in_coverflow(&mut app);
    (root, app)
}

fn flat(count: usize) -> (tempfile::TempDir, App) {
    let (root, mut app) = boot();
    let cards = (0..count)
        .map(|index| card(&format!("game-{index:02}"), State::Inactive, 0))
        .collect();
    let _ = app.update(Message::Loaded(Ok(cards)));
    in_coverflow(&mut app);
    (root, app)
}

/// Shows coverflow without saving it, with the strip measured at `WIDE`.
fn in_coverflow(app: &mut App) {
    let _ = app.switch_layout(ViewLayout::Coverflow);
    let _ = app.update(Message::Strip(Event::Measured(WIDE)));
}

fn press_with(app: &mut App, named: Named, modifiers: Modifiers) {
    let task = app.update(Message::KeyWithFocus(
        Key::Named(named),
        modifiers,
        iced::event::Status::Ignored,
        false,
    ));
    for message in crate::sort_control::tests::answers(app, task) {
        let _ = app.update(message);
    }
}

fn press(app: &mut App, named: Named) {
    press_with(app, named, Modifiers::empty());
}

fn selected(app: &App) -> &str {
    app.selected.as_deref().expect("a selection")
}

/// The game or collapsed section in the middle.
fn middle(app: &App) -> String {
    let places = app.grid_places();
    match places.strip[app.strip.target()] {
        Stop::Card(index) => places.ids[index].name().to_owned(),
        Stop::Collapsed { header, .. } => {
            format!("[{}]", places.headers[header].header.key.title())
        }
    }
}

fn select(app: &mut App, name: &str) {
    let _ = app.update(Message::Select(name.into()));
}

fn collapse(app: &mut App, section: &str) {
    let _ = app.update(Message::ToggleSection(tag(section)));
}

#[test]
fn with_nothing_selected_the_first_game_is_the_middle_and_the_selection() {
    let (_root, app) = flat(5);
    assert_eq!(selected(&app), "game-00");
    assert_eq!(middle(&app), "game-00");
    assert_eq!(app.strip.position(), 0.0);
    assert!(!app.panel_open);
}

#[test]
fn the_arrows_walk_the_strip_and_the_middle_follows_the_selection() {
    let (_root, mut app) = sectioned();
    select(&mut app, "b-2");
    assert_eq!(middle(&app), "b-2");
    press(&mut app, Named::ArrowRight);
    assert_eq!((selected(&app), middle(&app).as_str()), ("b-3", "b-3"));
    press(&mut app, Named::ArrowDown);
    assert_eq!(selected(&app), "c-0");
    press(&mut app, Named::ArrowDown);
    assert_eq!(selected(&app), "c-0");
    press(&mut app, Named::End);
    assert_eq!(selected(&app), "c-5");
    press(&mut app, Named::ArrowRight);
    assert_eq!(selected(&app), "c-5", "no wrap past the end");
    press(&mut app, Named::ArrowUp);
    assert_eq!(selected(&app), "b-0");
    press(&mut app, Named::Home);
    assert_eq!(selected(&app), "a-0");
    press(&mut app, Named::ArrowLeft);
    assert_eq!(selected(&app), "a-0", "no wrap past the start");
    press(&mut app, Named::ArrowUp);
    assert_eq!(selected(&app), "a-0");
    assert_eq!(app.strip.target(), 0);
}

#[test]
fn ungrouped_up_and_down_do_nothing() {
    let (_root, mut app) = flat(8);
    select(&mut app, "game-03");
    press(&mut app, Named::ArrowDown);
    assert_eq!(selected(&app), "game-03");
    press(&mut app, Named::ArrowUp);
    assert_eq!(selected(&app), "game-03");
}

#[test]
fn page_down_and_up_move_by_the_covers_on_screen() {
    let (_root, mut app) = flat(40);
    let covers = app.covers_per_screen();
    assert_eq!(covers, on_screen(app.strip_size()));
    assert!(covers > 1);
    press(&mut app, Named::PageDown);
    assert_eq!(app.strip.target(), covers);
    press(&mut app, Named::PageDown);
    assert_eq!(app.strip.target(), 2 * covers);
    press(&mut app, Named::PageUp);
    assert_eq!(app.strip.target(), covers);
    for _ in 0..10 {
        press(&mut app, Named::PageDown);
    }
    assert_eq!(selected(&app), "game-39");
    // A narrower strip shows fewer covers, so a page is shorter.
    let _ = app.update(Message::Strip(Event::Measured(Size::new(700.0, 900.0))));
    let narrow = app.covers_per_screen();
    assert!(narrow < covers, "{narrow} < {covers}");
    press(&mut app, Named::PageUp);
    assert_eq!(app.strip.target(), 39 - narrow);
}

#[test]
fn a_selection_filtered_out_hands_the_middle_to_the_first_game() {
    let (_root, mut app) = flat(12);
    select(&mut app, "game-07");
    let _ = app.update(Message::SearchChanged("me-1".into()));
    assert_eq!(selected(&app), "game-10");
    assert_eq!(app.strip.target(), 0);
    let _ = app.update(Message::SearchChanged(String::new()));
    // The new selection holds and the strip recenters on it.
    assert_eq!(selected(&app), "game-10");
    assert_eq!(app.strip.target(), 10);
}

/// Presses right `presses` times from rest, then lets two frames pass so
/// the strip is between stops. Returns where it's drawn.
fn glide_midway(app: &mut App, clock: &mut crate::clock::Fake, presses: usize) -> f32 {
    for _ in 0..presses {
        press(app, Named::ArrowRight);
    }
    frame(app, clock, 16);
    frame(app, clock, 50);
    let at = app.strip.position();
    assert!(!app.strip.settled());
    assert!(at.fract() != 0.0 && at < app.strip.target() as f32, "{at}");
    at
}

#[test]
fn filtering_mid_glide_retargets_from_where_the_strip_is() {
    // The selection survives the filter and its stop moves down.
    let (_root, mut app, mut clock) = moving(30, 12);
    let at = glide_midway(&mut app, &mut clock, 3);
    assert_eq!(app.strip.target(), 15);
    let _ = app.update(Message::SearchChanged("me-1".into()));
    assert_eq!((selected(&app), app.strip.target()), ("game-15", 5));
    assert_eq!(middle(&app), "game-15");
    assert_eq!(app.strip.position(), at, "no jump on the filter");
    assert!(!app.strip.settled());
    frame(&mut app, &mut clock, 16);
    let early = app.strip.position();
    assert!(early < at && early > 5.0, "{early} from {at}");
    frame(&mut app, &mut clock, 400);
    assert_eq!(app.strip.position(), 5.0);
    assert!(app.strip.settled());

    // A selection the filter drops hands the middle to the first game,
    // glide from the fractional position and all.
    let (_root, mut app, mut clock) = moving(30, 2);
    let at = glide_midway(&mut app, &mut clock, 6);
    assert_eq!(app.strip.target(), 8);
    let _ = app.update(Message::SearchChanged("me-1".into()));
    assert_eq!((selected(&app), app.strip.target()), ("game-10", 0));
    assert_eq!(middle(&app), "game-10");
    assert_eq!(app.strip.position(), at);
    // It carries its motion into the new glide before turning back.
    frame(&mut app, &mut clock, 16);
    let early = app.strip.position();
    assert!((early - at).abs() < 1.0, "{early} from {at}");
    frame(&mut app, &mut clock, 100);
    assert!(
        app.strip.position() < at,
        "{} from {at}",
        app.strip.position()
    );
    frame(&mut app, &mut clock, 400);
    assert_eq!(app.strip.position(), 0.0);
    assert!(app.strip.settled());
    assert_eq!(middle(&app), selected(&app));

    // Nothing matches: the strip rests with nothing to draw and nothing
    // left to glide to.
    let (_root, mut app, mut clock) = moving(30, 2);
    glide_midway(&mut app, &mut clock, 6);
    let _ = app.update(Message::SearchChanged("no such game".into()));
    assert!(app.grid_places().strip.is_empty());
    for _ in 0..3 {
        frame(&mut app, &mut clock, 400);
    }
    assert!(app.strip.settled() && !app.strip.active());
    assert_eq!(app.strip.position(), app.strip.target() as f32);
    assert!(geometry(app.strip.position(), 0, WIDE).covers.is_empty());
    {
        let mut element = app.strip_view();
        let _ = crate::layout_probe::render(&mut element, WIDE);
    }
    // The filter clearing brings the strip back to the selection.
    let _ = app.update(Message::SearchChanged(String::new()));
    frame(&mut app, &mut clock, 400);
    assert!(app.strip.settled());
    assert_eq!(app.strip.position(), app.strip.target() as f32);
    assert_eq!(middle(&app), selected(&app));
}

#[test]
fn search_random_pick_and_rescan_recenter_the_strip() {
    let (_root, mut app) = flat(12);
    select(&mut app, "game-05");
    assert_eq!(app.strip.target(), 5);
    // Down from search lands on the first stop.
    let task = app.update(Message::KeyWithFocus(
        Key::Named(Named::ArrowDown),
        Modifiers::empty(),
        iced::event::Status::Ignored,
        true,
    ));
    for message in crate::sort_control::tests::answers(&app, task) {
        let _ = app.update(message);
    }
    assert_eq!((selected(&app), app.strip.target()), ("game-00", 0));
    // A random pick selects some game; the middle is that game.
    let task = app.update(Message::Random(crate::random_pick::Event::Pick));
    for message in crate::sort_control::tests::answers(&app, task) {
        let _ = app.update(message);
    }
    let picked = selected(&app).to_owned();
    assert_eq!(middle(&app), picked);
    // A rescan that adds games before the selection moves its stop, and
    // the strip goes with it.
    let before = app.strip.target();
    let mut cards = app.cards.clone();
    cards.push(card("aaa-new", State::Inactive, 0));
    cards.push(card("aab-new", State::Inactive, 0));
    let _ = app.update(Message::Loaded(Ok(cards)));
    assert_eq!(selected(&app), picked);
    assert_eq!(middle(&app), picked);
    assert_eq!(app.strip.target(), before + 2);
}

#[test]
fn every_section_collapsed_makes_a_strip_of_section_cards() {
    let (_root, mut app) = sectioned();
    for section in ["a", "b", "c"] {
        collapse(&mut app, section);
    }
    let places = app.grid_places();
    assert!(places.ids.is_empty());
    assert_eq!(places.strip.len(), 3);
    // The middle is the first card, with its first game selected and the
    // panel hidden by it.
    assert_eq!(middle(&app), "[a]");
    assert_eq!(selected(&app), "a-0");
    assert_eq!(app.cursor, Some(Cursor::Header(tag("a"))));
    press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0");
    press(&mut app, Named::End);
    assert_eq!(middle(&app), "[c]");
    press(&mut app, Named::Home);
    assert_eq!(middle(&app), "[a]");
    press(&mut app, Named::ArrowDown);
    assert_eq!(middle(&app), "[b]");
    // A card keeps its place even when the selection goes.
    app.selected = None;
    let _ = app.update(Message::Strip(Event::Measured(WIDE)));
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0");
}

#[test]
fn a_game_selected_inside_a_collapsed_section_brings_its_card_to_the_middle() {
    let (_root, mut app) = sectioned();
    collapse(&mut app, "b");
    select(&mut app, "c-2");
    let _ = app.update(Message::OpenCard("b-3".into()));
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0");
    assert!(app.panel_hidden_by_card());
}

#[test]
fn enter_on_a_section_card_opens_it_on_its_first_game() {
    let (_root, mut app) = sectioned();
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "[b]");
    press(&mut app, Named::Enter);
    assert!(!app.collapsed.contains(&tag("b")));
    assert_eq!(selected(&app), "b-0");
    assert_eq!(middle(&app), "b-0");
    assert_eq!(app.cursor, Some(Cursor::Card(SlotId::new(tag("b"), "b-0"))));
}

#[test]
fn f_and_space_do_nothing_on_a_section_card() {
    let (_root, mut app) = sectioned();
    // b-0 shows in c too, so it's in view while b's card is in the middle.
    let mut cards = app.cards.clone();
    for card in &mut cards {
        if card.name == "b-0" {
            card.tags.push("c".into());
        }
    }
    let _ = app.update(Message::Loaded(Ok(cards)));
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "[b]");
    let task = app.update(Message::KeyWithFocus(
        Key::Character("f".into()),
        Modifiers::empty(),
        iced::event::Status::Ignored,
        false,
    ));
    for message in crate::sort_control::tests::answers(&app, task) {
        let _ = app.update(message);
    }
    assert!(app.cards.iter().all(|card| !card.favorite));
    press(&mut app, Named::Space);
    assert!(app.marked.is_empty());
    // On a game they work as anywhere.
    press(&mut app, Named::ArrowLeft);
    press(&mut app, Named::Space);
    assert!(app.marked.contains("a-5"));
}

#[test]
fn a_header_cursor_from_the_grid_becomes_its_card_or_its_first_game() {
    let (_root, mut app) = sectioned();
    let _ = app.switch_layout(ViewLayout::Grid);
    select(&mut app, "b-3");
    collapse(&mut app, "b");
    assert_eq!(app.cursor, Some(Cursor::Header(tag("b"))));
    let _ = app.switch_layout(ViewLayout::Coverflow);
    let _ = app.update(Message::Strip(Event::Measured(WIDE)));
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0");
    assert!(app.panel_hidden_by_card());
    // A header on an open section goes to its first game.
    let _ = app.switch_layout(ViewLayout::Grid);
    collapse(&mut app, "b");
    app.cursor = Some(Cursor::Header(tag("c")));
    app.selected = Some("c-4".into());
    let _ = app.switch_layout(ViewLayout::Coverflow);
    let _ = app.update(Message::Strip(Event::Measured(WIDE)));
    assert_eq!((selected(&app), middle(&app).as_str()), ("c-0", "c-0"));
    assert!(!app.panel_hidden_by_card());
}

#[test]
fn a_section_card_hides_the_panel_until_the_next_game_and_esc_leaves_it() {
    let (_root, mut app) = sectioned();
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    assert!(app.panel_open);
    let room = app.strip_size();
    press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "[b]");
    assert!(app.panel_open, "hidden, not closed");
    assert!(app.panel_hidden_by_card());
    // The strip keeps the panel's room, so it doesn't move.
    assert_eq!(app.strip_size(), room);
    // Esc and closing the panel leave it for the next game.
    press(&mut app, Named::Escape);
    assert!(app.panel_open);
    let _ = app.update(Message::ClosePanel);
    assert!(app.panel_open);
    press(&mut app, Named::ArrowRight);
    assert_eq!(selected(&app), "c-0");
    assert!(app.panel_open && !app.panel_hidden_by_card());
    // On a game Esc closes it as usual.
    press(&mut app, Named::Escape);
    assert!(!app.panel_open);
}

#[test]
fn a_hidden_panel_draws_nothing_in_its_room() {
    let (_root, mut app) = sectioned();
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    app.panel_motion.snap(true);
    // A pixel inside the panel's room, clear of the strip's covers.
    let size = app.window_size;
    let at =
        ((size.height * 0.85) as usize * size.width as usize + (size.width - 100.0) as usize) * 4;
    let pixel = |app: &App| {
        let mut view = app.view();
        crate::layout_probe::render(&mut view, size)[at..at + 4].to_vec()
    };
    let shown = pixel(&app);
    press(&mut app, Named::ArrowRight);
    assert!(app.panel_hidden_by_card());
    let hidden = pixel(&app);
    assert_ne!(shown, hidden, "the panel's surface is gone");
    press(&mut app, Named::ArrowRight);
    assert_eq!(pixel(&app), shown, "and back on the next game");
}

/// The bounds of the container or focus control with `id` in the window.
fn find(
    window: &mut crate::more_menu::tests::Window,
    app: &App,
    id: iced::widget::Id,
) -> Option<Rectangle> {
    struct Find(iced::widget::Id, Option<Rectangle>);
    impl iced::advanced::widget::Operation<Option<Rectangle>> for Find {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<Option<Rectangle>>),
        ) {
            operate(self);
        }
        fn container(&mut self, id: Option<&iced::widget::Id>, bounds: Rectangle) {
            if id == Some(&self.0) {
                self.1 = Some(bounds);
            }
        }
        fn focusable(
            &mut self,
            id: Option<&iced::widget::Id>,
            bounds: Rectangle,
            _state: &mut dyn iced::advanced::widget::operation::Focusable,
        ) {
            if id == Some(&self.0) {
                self.1 = Some(bounds);
            }
        }
        fn finish(&self) -> iced::advanced::widget::operation::Outcome<Option<Rectangle>> {
            iced::advanced::widget::operation::Outcome::Some(self.1)
        }
    }
    let found = std::sync::Arc::new(std::sync::Mutex::new(None));
    let sink = found.clone();
    let mut laid = window.lay_out(app);
    laid.run(Box::new(iced::advanced::widget::operation::map(
        Find(id, None),
        move |bounds| *sink.lock().unwrap() = bounds,
    )));
    drop(laid);
    *found.lock().unwrap()
}

/// The strip widget's bounds in the window.
fn strip_bounds(window: &mut crate::more_menu::tests::Window, app: &App) -> Rectangle {
    find(
        window,
        app,
        iced::widget::Id::new(crate::coverflow_widget::ID),
    )
    .expect("the strip is on screen")
}

/// Where the cover at `stop` is drawn in the window now.
fn cover_at(window: &mut crate::more_menu::tests::Window, app: &App, stop: usize) -> Rectangle {
    let bounds = strip_bounds(window, app);
    let area = area(bounds, app.panel_open);
    let places = app.grid_places();
    let drawn = cover(
        &geometry(app.strip.position(), places.strip.len(), area.size()),
        stop,
    );
    drawn.bounds + iced::Vector::new(area.x, area.y)
}

#[test]
fn the_window_reports_the_strips_size_and_the_strip_fills_the_library() {
    let (_root, mut app) = flat(10);
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    let bounds = strip_bounds(&mut window, &app);
    assert_eq!(app.strip.size(), bounds.size());
    assert!(bounds.width > 0.0 && bounds.height > 0.0);
}

#[test]
fn a_click_on_a_side_cover_centers_it_and_on_the_middle_selects_it() {
    let (_root, mut app) = flat(10);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    // Shut at once, so its closing slide doesn't cover the side covers.
    app.panel_motion.snap(false);
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    let side = cover_at(&mut window, &app, 6);
    // Right of the nearer cover that overlaps it.
    window.click(
        &mut app,
        Point::new(side.x + side.width - 4.0, side.center_y()),
    );
    assert_eq!((selected(&app), app.strip.target()), ("game-06", 6));
    assert!(!app.panel_open, "a side cover only moves");
    let middle = cover_at(&mut window, &app, 6);
    window.click(&mut app, middle.center());
    assert!(app.panel_open, "the middle opens like a grid card");
    assert_eq!(selected(&app), "game-06");
}

/// A left press at `point`, and what the widgets publish for it.
/// Each press comes 50 ms after the last on `clock`, well inside a double
/// click's time however loaded the machine is.
fn press_at(
    window: &mut crate::more_menu::tests::Window,
    app: &mut App,
    point: Point,
    clock: &mut crate::clock::Fake,
) -> Vec<Message> {
    clock.advance(std::time::Duration::from_millis(50));
    let mut messages = Vec::new();
    let mut laid = window.lay_out(app);
    messages.extend(laid.event_at(
        &iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)),
        iced::mouse::Cursor::Available(point),
    ));
    let tree = laid.into_tree();
    *window = crate::more_menu::tests::Window::with_tree(tree);
    window.send(app, messages.clone());
    messages
}

fn double_clicked(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|message| matches!(message, Message::DoubleClick(_)))
}

#[test]
fn a_quick_second_click_on_another_middle_cover_isnt_a_double_click() {
    let (_root, mut app) = flat(10);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-04");
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    // A side cover, then the middle it became.
    let side = cover_at(&mut window, &app, 5);
    let point = Point::new(side.x + side.width - 4.0, side.center_y());
    assert!(!double_clicked(&press_at(
        &mut window,
        &mut app,
        point,
        &mut clock
    )));
    assert_eq!(selected(&app), "game-05");
    // Pressing there again at once isn't a double click on the cover it
    // centered.
    assert!(!double_clicked(&press_at(
        &mut window,
        &mut app,
        point,
        &mut clock
    )));
    select(&mut app, "game-05");
    // The panel comes and goes with these presses, moving the strip, so
    // the middle is found again each time.
    let middle = |window: &mut crate::more_menu::tests::Window, app: &App| {
        cover_at(window, app, app.strip.target()).center()
    };
    let point = middle(&mut window, &app);
    assert!(!double_clicked(&press_at(
        &mut window,
        &mut app,
        point,
        &mut clock
    )));
    // The middle, then a key moves another one there: the same spot again
    // at once is a plain press on whatever is there now.
    press(&mut app, Named::ArrowRight);
    assert_eq!(selected(&app), "game-06");
    assert!(!double_clicked(&press_at(
        &mut window,
        &mut app,
        point,
        &mut clock
    )));
    select(&mut app, "game-06");
    let _ = app.update(Message::ClosePanel);
    app.panel_motion.snap(false);
    let point = middle(&mut window, &app);
    assert!(!double_clicked(&press_at(
        &mut window,
        &mut app,
        point,
        &mut clock
    )));
    // Twice on the same middle cover is a double click, though the first
    // press toggled the panel and moved the strip from under the pointer.
    let messages = press_at(&mut window, &mut app, point, &mut clock);
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::DoubleClick(name) if name == "game-06")),
        "{messages:?}"
    );
}

#[test]
fn two_presses_on_the_middle_too_far_apart_are_not_a_double_click() {
    let (_root, mut app) = flat(10);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    app.panel_motion.snap(false);
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    let point = cover_at(&mut window, &app, 4).center();
    assert!(!double_clicked(&press_at(
        &mut window,
        &mut app,
        point,
        &mut clock
    )));
    clock.advance(std::time::Duration::from_millis(400));
    // The panel the first press opened moved the strip, but the same spot
    // still counts for the same cover: only the time rules it out.
    assert!(!double_clicked(&press_at(
        &mut window,
        &mut app,
        point,
        &mut clock
    )));
}

#[test]
fn a_click_on_a_section_card_centers_it_then_opens_it() {
    let (_root, mut app) = sectioned();
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    let card = cover_at(&mut window, &app, 6);
    window.click(
        &mut app,
        Point::new(card.x + card.width - 4.0, card.center_y()),
    );
    assert_eq!(middle(&app), "[b]");
    assert!(app.collapsed.contains(&tag("b")));
    let card = cover_at(&mut window, &app, 6);
    window.click(&mut app, card.center());
    assert!(!app.collapsed.contains(&tag("b")));
    assert_eq!(middle(&app), "b-0");
}

#[test]
fn the_wheel_moves_one_cover_per_notch_either_way() {
    let (_root, mut app) = flat(10);
    select(&mut app, "game-04");
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    let point = strip_bounds(&mut window, &app).center();
    let mut wheel = |app: &mut App, delta| {
        window.event_at(
            app,
            iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta }),
            point,
        );
    };
    use iced::mouse::ScrollDelta::{Lines, Pixels};
    wheel(&mut app, Lines { x: 0.0, y: -1.0 });
    assert_eq!(selected(&app), "game-05");
    wheel(&mut app, Lines { x: 0.0, y: 2.0 });
    assert_eq!(selected(&app), "game-03");
    // Sideways counts too.
    wheel(&mut app, Lines { x: -1.0, y: 0.0 });
    assert_eq!(selected(&app), "game-04");
    // A touchpad's pixels add up to notches.
    wheel(&mut app, Pixels { x: 0.0, y: -40.0 });
    assert_eq!(selected(&app), "game-04");
    wheel(&mut app, Pixels { x: 0.0, y: -40.0 });
    assert_eq!(selected(&app), "game-05");
}

#[test]
fn the_label_above_the_strip_collapses_the_middle_section() {
    let (_root, mut app) = sectioned();
    select(&mut app, "b-2");
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    let label = find(&mut window, &app, tag("b").header_id()).expect("the label is on screen");
    window.click(&mut app, label.center());
    assert!(app.collapsed.contains(&tag("b")));
    assert_eq!(middle(&app), "[b]");
    // Ungrouped there's no label.
    let (_root, flat_app) = flat(4);
    let places = flat_app.grid_places();
    assert!(places.headers.is_empty());
}

#[test]
fn the_zoom_and_titles_hide_and_the_zoom_keys_do_nothing() {
    let (_root, mut app) = flat(10);
    assert!(!app.zoom_allowed());
    let zoom = app.zoom;
    let _ = app.update(Message::Zoom(crate::zoom::Event::Key(crate::zoom::Key::In)));
    assert_eq!(app.zoom, zoom);
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    for id in [
        crate::zoom_control::SLIDER_ID,
        crate::zoom_control::POSTER_ONLY_ID,
    ] {
        assert_eq!(window.bounds(&app, id), None, "{id}");
    }
}

fn art_card(name: &str) -> crate::library::Card {
    let mut card = card(name, State::Inactive, 0);
    card.art = Some(crate::tests::art_file(&format!("/tmp/{name}.png"), 1));
    card
}

fn with_art(count: usize, size: Size) -> (tempfile::TempDir, App) {
    let (root, mut app) = boot();
    let cards = (0..count)
        .map(|index| art_card(&format!("game-{index:02}")))
        .collect();
    let _ = app.update(Message::Loaded(Ok(cards)));
    let _ = app.switch_layout(ViewLayout::Coverflow);
    let _ = app.update(Message::Strip(Event::Measured(size)));
    (root, app)
}

fn art_of(app: &App, name: &str) -> crate::library::ArtFile {
    app.cards
        .iter()
        .find(|card| card.name == name)
        .and_then(|card| card.art.clone())
        .expect("art")
}

fn kinds(keys: &[(ArtKey, bool)], kind: fn(&artwork::Kind) -> bool) -> Vec<String> {
    let mut names: Vec<String> = keys
        .iter()
        .filter(|((_, held), _)| kind(held))
        .map(|((file, _), _)| {
            file.path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

fn is_grid(kind: &artwork::Kind) -> bool {
    *kind == artwork::Kind::Grid
}

fn is_cover(kind: &artwork::Kind) -> bool {
    matches!(kind, artwork::Kind::Cover(_))
}

#[test]
fn the_strip_wants_the_drawn_posters_and_the_middle_three_large() {
    let (_root, mut app) = with_art(20, Size::new(2400.0, 1400.0));
    select(&mut app, "game-10");
    let keys = app.strip_art();
    // Six each way: the nine on screen and two more past each end.
    let posters: Vec<String> = (4..=16).map(|index| format!("game-{index:02}")).collect();
    assert_eq!(kinds(&keys, is_grid), posters);
    assert_eq!(kinds(&keys, is_cover), ["game-09", "game-10", "game-11"]);
    // The middle's poster comes first, then its large cover is wanted.
    assert_eq!(keys[0].0, (art_of(&app, "game-10"), artwork::Kind::Grid));
    // What the strip wants is what eviction protects.
    assert_eq!(
        app.visible_art,
        keys.iter().map(|(key, _)| key.clone()).collect()
    );
    // A small window decodes nothing larger than the grid poster.
    resize(&mut app, Size::new(900.0, 600.0));
    assert!(kinds(&app.strip_art(), is_cover).is_empty());
}

#[test]
fn no_large_cover_is_asked_for_while_the_strip_moves() {
    let (_root, mut app) = with_art(20, Size::new(2400.0, 1400.0));
    select(&mut app, "game-10");
    let clock = crate::clock::Fake::start();
    app.strip.go(11, false, None, clock.now());
    assert!(!app.strip.settled());
    let keys = app.strip_art();
    assert!(kinds(&keys, is_cover).is_empty(), "{keys:?}");
    assert!(!kinds(&keys, is_grid).is_empty());
}

#[test]
fn a_large_cover_that_left_the_middle_while_decoding_is_dropped() {
    let (_root, mut app) = with_art(20, Size::new(2400.0, 1400.0));
    select(&mut app, "game-10");
    let kind = app.cover_kind().expect("a large cover");
    let pixel = image::Handle::from_rgba(1, 1, vec![0; 4]);
    let stale = (art_of(&app, "game-02"), kind);
    app.art_loaded(stale.clone(), false, pixel.clone());
    assert!(!app.images.contains(&stale, false));
    let fresh = (art_of(&app, "game-10"), kind);
    app.art_loaded(fresh.clone(), false, pixel);
    assert!(app.images.contains(&fresh, false));
}

#[test]
fn a_larger_cover_already_held_is_kept_after_a_shrink() {
    let (_root, mut app) = with_art(20, Size::new(2400.0, 1400.0));
    select(&mut app, "game-10");
    let big = app.cover_kind().expect("a large cover");
    let pixel = image::Handle::from_rgba(1, 1, vec![0; 4]);
    let held = (art_of(&app, "game-10"), big);
    app.art_loaded(held.clone(), false, pixel);
    resize(&mut app, Size::new(1800.0, 1100.0));
    let smaller = app.cover_kind().expect("still large");
    assert_ne!(smaller, big);
    let keys = app.strip_art();
    assert!(keys.iter().any(|(key, _)| *key == held), "{keys:?}");
    assert!(
        !keys
            .iter()
            .any(|(key, _)| *key == (art_of(&app, "game-10"), smaller))
    );
    // The two neighbors have none, so they want the size that fits now.
    assert!(
        keys.iter()
            .any(|(key, _)| *key == (art_of(&app, "game-11"), smaller))
    );
}

#[test]
fn the_middle_draws_its_large_cover_once_it_arrives_and_the_poster_until_then() {
    let (_root, mut app) = with_art(20, Size::new(2400.0, 1400.0));
    select(&mut app, "game-10");
    let card = app
        .cards
        .iter()
        .find(|card| card.name == "game-10")
        .cloned()
        .unwrap();
    let poster = image::Handle::from_rgba(2, 3, vec![0; 24]);
    app.images.insert(
        (art_of(&app, "game-10"), artwork::Kind::Grid),
        false,
        poster.clone(),
    );
    assert_eq!(app.strip_handle(&card, 10), Some(poster.clone()));
    let large = image::Handle::from_rgba(4, 6, vec![0; 96]);
    let kind = app.cover_kind().unwrap();
    app.art_loaded((art_of(&app, "game-10"), kind), false, large.clone());
    assert_eq!(app.strip_handle(&card, 10), Some(large));
    // Two stops out it's the poster, large or not.
    assert_eq!(app.strip_handle(&card, 12), Some(poster));
}

#[test]
fn the_middle_draws_its_art_and_the_side_covers_draw_darker() {
    let (_root, mut app) = with_art(9, WIDE);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    for card in app.cards.clone() {
        let key = (card.art.clone().unwrap(), artwork::Kind::Grid);
        app.images.insert(
            key,
            false,
            // About the size drawn: tiny-skia places a scaled image in
            // whole source pixels, so a tiny one lands far off.
            image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495)),
        );
    }
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    let at = |point: Point| {
        let index = (point.y as usize * WIDE.width as usize + point.x as usize) * 4;
        pixels[index..index + 4].to_vec()
    };
    // Ungrouped there's no label, so the strip has the whole height.
    let geometry = geometry(app.strip.position(), 9, WIDE);
    let middle = at(cover(&geometry, 4).bounds.center());
    assert_eq!(middle, [200, 0, 0, 255]);
    // The outermost cover's right part shows past its neighbor, darker.
    let side = cover(&geometry, 8).bounds;
    let side = at(Point::new(side.x + side.width * 0.8, side.center_y()));
    assert!(side[0] + 60 < middle[0] && side[0] > 0, "{side:?}");
}

#[test]
fn a_switch_into_coverflow_centers_the_kept_selection_and_back_shows_it() {
    let (_root, mut app) = flat(40);
    let _ = app.switch_layout(ViewLayout::Grid);
    app.viewport_width = 1000.0;
    app.viewport_height = 600.0;
    select(&mut app, "game-27");
    let _ = app.switch_layout(ViewLayout::Coverflow);
    assert_eq!(middle(&app), "game-27");
    assert_eq!(app.strip.target(), 27);
    let _ = app.switch_layout(ViewLayout::Grid);
    let places = app.grid_places();
    let slot = places.slots[places.first("game-27").unwrap()];
    assert!(
        slot.y >= app.scroll_offset,
        "{slot:?} at {}",
        app.scroll_offset
    );
    assert!(
        slot.y + slot.height <= app.scroll_offset + app.viewport_height,
        "{slot:?} at {}",
        app.scroll_offset
    );
}

#[test]
fn a_saved_coverflow_starts_on_the_first_game() {
    let root = tempfile::tempdir().unwrap();
    let config = crate::wineo_dirs::home_config_dir(root.path());
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("library.toml"),
        "schema_version = 1\n[view]\nlayout = \"coverflow\"\n",
    )
    .unwrap();
    let home = root.path().to_owned();
    let paths = wineo_core::paths::Paths::from_lookup(move |key| {
        (key == "HOME").then(|| home.as_os_str().to_owned())
    })
    .unwrap();
    let mut app = App::boot(paths).0;
    assert_eq!(app.layout, ViewLayout::Coverflow);
    let cards = (0..3)
        .map(|index| card(&format!("game-{index}"), State::Inactive, 0))
        .collect();
    let _ = app.update(Message::Loaded(Ok(cards)));
    assert_eq!(selected(&app), "game-0");
    assert_eq!(middle(&app), "game-0");
}

#[test]
fn esc_on_a_section_card_clears_the_search_and_leaves_the_panel() {
    let (_root, mut app) = sectioned();
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    let _ = app.update(Message::SearchChanged("-".into()));
    press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "[b]");
    press(&mut app, Named::Escape);
    assert!(app.search.is_empty(), "Esc fell through to the search");
    assert!(app.panel_open);
    assert_eq!(middle(&app), "[b]");
}

#[test]
fn the_strip_takes_no_input_under_a_dialog() {
    let (_root, mut app) = flat(10);
    select(&mut app, "game-04");
    app.close_prompt = true;
    let places = app.grid_places();
    let id = StopId::of(&places, places.strip[6]).unwrap();
    let _ = app.update(Message::Strip(Event::Center(id.clone())));
    assert_eq!(selected(&app), "game-04");
    app.close_prompt = false;
    let _ = app.update(Message::Strip(Event::Center(id)));
    assert_eq!(selected(&app), "game-06");
}

#[test]
fn a_narrow_strip_holds_six_each_way_and_no_more() {
    let (_root, mut app) = with_art(20, Size::new(500.0, 900.0));
    select(&mut app, "game-10");
    let shown = on_screen(app.strip_size());
    assert!(shown < 9, "{shown}");
    let posters: Vec<String> = (4..=16).map(|index| format!("game-{index:02}")).collect();
    assert_eq!(kinds(&app.strip_art(), is_grid), posters);
    // At the start there's nothing before it to hold.
    select(&mut app, "game-00");
    assert_eq!(kinds(&app.strip_art(), is_grid)[0], "game-00");
    assert_eq!(kinds(&app.strip_art(), is_grid).len(), 7);
}

#[test]
fn large_covers_count_against_the_budget_and_age_out_once_past_the_middle() {
    let (_root, mut app) = with_art(30, Size::new(2400.0, 1400.0));
    let kind = app.cover_kind().expect("a large cover");
    let artwork::Kind::Cover(height) = kind else {
        unreachable!()
    };
    let width = u32::from(height) * 2 / 3;
    let cover = || {
        image::Handle::from_rgba(
            width,
            u32::from(height),
            vec![0; (width * u32::from(height) * 4) as usize],
        )
    };
    let one = (width * u32::from(height) * 4) as usize;
    // Room for four large covers.
    app.images = crate::art_cache::ArtCache::with_budget(4 * one);
    let mut held = Vec::new();
    for middle in [5, 15, 25] {
        select(&mut app, &format!("game-{middle:02}"));
        for stop in middle - 1..=middle + 1 {
            let key = (art_of(&app, &format!("game-{stop:02}")), kind);
            app.art_loaded(key.clone(), false, cover());
            held.push(key);
        }
    }
    assert!(app.images.bytes() <= 4 * one, "{}", app.images.bytes());
    // The middle three of the last stop stay; the first ones went.
    for key in &held[6..] {
        assert!(app.images.contains(key, false), "{key:?}");
    }
    assert!(!app.images.contains(&held[0], false));
    assert!(!app.images.contains(&held[3], false));
}

#[test]
fn a_large_cover_is_two_thirds_as_wide_as_its_step() {
    let mut png = Vec::new();
    ::image::DynamicImage::ImageRgba8(::image::RgbaImage::new(1000, 1500))
        .write_to(
            &mut std::io::Cursor::new(&mut png),
            ::image::ImageFormat::Png,
        )
        .unwrap();
    for (step, size) in [(720, (480, 720)), (1200, (800, 1200))] {
        let handle = artwork::decode_bytes(&png, artwork::Kind::Cover(step)).unwrap();
        let iced::widget::image::Handle::Rgba { width, height, .. } = handle else {
            panic!("decoded to pixels");
        };
        assert_eq!((width, height), size, "{step}");
    }
}

#[test]
fn the_display_scale_sizes_the_large_cover() {
    let (_root, mut app) = with_art(20, WIDE);
    assert_eq!(app.cover_kind(), Some(artwork::Kind::Cover(720)));
    let _ = app.update(Message::DisplayScale(2.0));
    assert_eq!(app.cover_kind(), Some(artwork::Kind::Cover(1200)));
    let _ = app.update(app.window_event(iced::window::Event::Rescaled(1.0)));
    assert_eq!(app.cover_kind(), Some(artwork::Kind::Cover(720)));
}

/// Ctrl and `key` as the window delivers it: to the widgets, then the app.
fn ctrl(window: &mut crate::more_menu::tests::Window, app: &mut App, key: &str) {
    let key = Key::Character(key.into());
    let event = iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key.clone(),
        physical_key: iced::keyboard::key::Physical::Unidentified(
            iced::keyboard::key::NativeCode::Unidentified,
        ),
        location: iced::keyboard::Location::Standard,
        modifiers: Modifiers::COMMAND,
        text: None,
        repeat: false,
    });
    let mut laid = window.lay_out(app);
    let (mut messages, status) = laid.event_with_status(&event, iced::mouse::Cursor::Unavailable);
    drop(laid);
    messages.push(Message::Key(key, Modifiers::COMMAND, status));
    window.send(app, messages);
}

#[test]
fn the_zoom_keys_do_nothing_in_coverflow_as_in_the_list() {
    let (_root, mut app) = flat(10);
    for (layout, moves) in [
        (ViewLayout::Grid, true),
        (ViewLayout::List, false),
        (ViewLayout::Coverflow, false),
    ] {
        let _ = app.switch_layout(layout);
        app.zoom = 100;
        let mut window = crate::more_menu::tests::Window::new(&mut app);
        ctrl(&mut window, &mut app, "=");
        assert_eq!(app.zoom != 100, moves, "{layout:?} in");
        app.zoom = 100;
        ctrl(&mut window, &mut app, "-");
        assert_eq!(app.zoom != 100, moves, "{layout:?} out");
        app.zoom = 150;
        ctrl(&mut window, &mut app, "0");
        assert_eq!(app.zoom != 150, moves, "{layout:?} reset");
    }
}

/// The strip drawn at `WIDE` with every game's art one solid red, and the
/// middle cover's bounds.
fn drawn(app: &mut App) -> (Vec<u8>, Rectangle) {
    for card in app.cards.clone() {
        let key = (card.art.clone().unwrap(), artwork::Kind::Grid);
        app.images.insert(
            key,
            false,
            // About the size drawn: tiny-skia places a scaled image in
            // whole source pixels, so a tiny one lands far off.
            image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495)),
        );
    }
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    let middle = cover(
        &geometry(app.strip.position(), app.cards.len(), WIDE),
        app.strip.target(),
    );
    (pixels, middle.bounds)
}

#[test]
fn the_caption_draws_its_title_and_status_one_line_each() {
    let (_root, mut app) = flat(9);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    let caption = geometry(app.strip.position(), 9, WIDE).caption;
    // Nothing else draws below the covers, so any ink there is caption.
    let ink: Vec<(f32, f32)> = (caption.y as usize..WIDE.height as usize)
        .flat_map(|y| (0..WIDE.width as usize).map(move |x| (x, y)))
        .filter(|&(x, y)| pixels[(y * WIDE.width as usize + x) * 4 + 3] > 0)
        .map(|(x, y)| (x as f32, y as f32))
        .collect();
    let lowest = ink.iter().map(|&(_, y)| y).fold(0.0, f32::max);
    assert!(
        lowest < caption.y + caption.height,
        "ink {} px below the caption's top",
        lowest - caption.y
    );
    // The title runs across, not down: "game-04" is far wider than a glyph.
    let title = ink
        .iter()
        .filter(|&&(_, y)| y < caption.y + 20.0)
        .map(|&(x, _)| x);
    let (left, right) = title.fold((f32::MAX, 0.0f32), |(l, r), x| (l.min(x), r.max(x)));
    assert!(right - left > 40.0, "title {} px wide", right - left);
    // So does the status line under it: its dot and "inactive", one line
    // high.
    let status: Vec<(f32, f32)> = ink
        .iter()
        .copied()
        .filter(|&(_, y)| y > caption.y + 22.0)
        .collect();
    let (top, bottom) = status
        .iter()
        .fold((f32::MAX, 0.0f32), |(t, b), &(_, y)| (t.min(y), b.max(y)));
    let (left, right) = status
        .iter()
        .fold((f32::MAX, 0.0f32), |(l, r), &(x, _)| (l.min(x), r.max(x)));
    assert!(!status.is_empty(), "the status line draws");
    assert!(bottom - top < 13.0 * 1.3, "status {} px tall", bottom - top);
    assert!(right - left > 40.0, "status {} px wide", right - left);
}

fn pixel(pixels: &[u8], point: Point) -> [u8; 4] {
    let index = (point.y as usize * WIDE.width as usize + point.x as usize) * 4;
    pixels[index..index + 4].try_into().unwrap()
}

/// Where a badge's chip sits on a cover `bounds` large, left or right.
fn chip(bounds: Rectangle, left: bool) -> Rectangle {
    let scale = bounds.height / GridLayout::default().poster_height();
    let (size, margin) = (
        crate::library_actions::MARK_SIZE * scale,
        crate::library_actions::MARK_MARGIN * scale,
    );
    let x = if left {
        bounds.x + margin
    } else {
        bounds.x + bounds.width - margin - size
    };
    Rectangle::new(Point::new(x, bounds.y + margin), Size::new(size, size))
}

#[test]
fn a_favorite_cover_shows_the_star_and_a_marked_one_the_check() {
    let (_root, mut app) = with_art(9, WIDE);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    let (plain, middle) = drawn(&mut app);
    let star = chip(middle, false);
    let check = chip(middle, true);
    let red = [200, 0, 0, 255];
    assert_eq!(pixel(&plain, star.center()), red);
    assert_eq!(pixel(&plain, check.center()), red);
    for card in &mut app.cards {
        if card.name == "game-04" {
            card.favorite = true;
        }
    }
    app.marked.insert("game-04".into());
    let (badged, _) = drawn(&mut app);
    // The star's white glyph at its chip's middle.
    let center = pixel(&badged, star.center());
    assert!(center[0] > 230 && center[1] > 230, "{center:?}");
    // The check's chip in the primary color, beside its glyph.
    let ring = pixel(
        &badged,
        Point::new(check.x + check.width * 0.15, check.center_y()),
    );
    let primary = app.palette.primary.into_rgba8();
    for channel in 0..3 {
        assert!(
            ring[channel].abs_diff(primary[channel]) < 30,
            "{ring:?} vs {primary:?}"
        );
    }
    // Scaled with the cover: twice the grid's 24 px at this size.
    assert!(star.width > 1.9 * crate::library_actions::MARK_SIZE);
}

#[test]
fn delete_does_nothing_on_a_section_card() {
    let (_root, mut app) = sectioned();
    // b-0 shows in c too, so Delete can't fall back on it being hidden.
    let mut cards = app.cards.clone();
    for card in &mut cards {
        if card.name == "b-0" {
            card.tags.push("c".into());
        }
    }
    let _ = app.update(Message::Loaded(Ok(cards)));
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "[b]");
    press(&mut app, Named::Delete);
    assert!(app.removal.is_none());
    // On a game it asks as anywhere.
    press(&mut app, Named::ArrowLeft);
    press(&mut app, Named::Delete);
    assert!(app.removal.is_some());
}

#[test]
fn entering_full_screen_resizes_the_strip_to_the_new_window() {
    let (_root, mut app) = flat(30);
    let _ = app.switch_layout(ViewLayout::Grid);
    app.coverflow_fullscreen = true;
    select(&mut app, "game-12");
    let _ = app.update(Message::ClosePanel);
    app.panel_motion.snap(false);
    let _ = app.set_layout(ViewLayout::Coverflow);
    assert_eq!(app.fullscreen, crate::fullscreen::Owner::Switch);
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    let before = strip_bounds(&mut window, &app);
    assert_eq!(app.strip.size(), before.size());
    let covers = app.covers_per_screen();
    // The compositor answers with the screen's size.
    let _ = app.update(app.window_event(iced::window::Event::Resized(Size::new(2560.0, 1440.0))));
    window.frame(&mut app);
    let after = strip_bounds(&mut window, &app);
    assert!(after.width > before.width && after.height > before.height);
    // What the app sizes from is the strip as now laid out, not before.
    assert_eq!(app.strip.size(), after.size());
    assert_eq!(app.strip_size(), after.size());
    assert!(app.covers_per_screen() >= covers);
    // The middle cover is drawn at the new size, and clicks find it there.
    let middle = cover_at(&mut window, &app, 12);
    assert_eq!(middle.size(), middle_size(after.size()));
    assert!((middle.center_x() - (after.x + after.width / 2.0)).abs() <= 1.0);
    window.click(&mut app, middle.center());
    assert!(app.panel_open);
    assert_eq!(selected(&app), "game-12");
}

/// The strip resized to `size` and the resize settled.
fn resize(app: &mut App, size: Size) {
    let _ = app.update(Message::Strip(Event::Measured(size)));
    let generation = app.strip.resize_generation();
    let _ = app.update(Message::Strip(Event::ResizeSettled(generation)));
}

/// `sectioned`, with `game` also tagged `also`.
fn sectioned_with(game: &str, also: &str) -> (tempfile::TempDir, App) {
    let (root, mut app) = sectioned();
    let mut cards = app.cards.clone();
    for card in &mut cards {
        if card.name == game {
            card.tags.push(also.into());
        }
    }
    let _ = app.update(Message::Loaded(Ok(cards)));
    (root, app)
}

#[test]
fn collapsing_from_a_game_also_in_an_open_section_rests_on_the_card() {
    let (_root, mut app) = sectioned_with("b-2", "c");
    select(&mut app, "b-2");
    assert_eq!(app.selected_slot().unwrap().section(), &tag("b"));
    collapse(&mut app, "b");
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0");
    assert!(app.panel_hidden_by_card());
}

#[test]
fn collapsing_from_a_game_also_in_an_earlier_collapsed_section_rests_on_its_own_card() {
    let (_root, mut app) = sectioned_with("b-2", "a");
    select(&mut app, "c-0");
    collapse(&mut app, "a");
    select(&mut app, "b-2");
    assert_eq!(app.selected_slot().unwrap().section(), &tag("b"));
    collapse(&mut app, "b");
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0");
}

#[test]
fn a_new_sort_keeps_the_card_with_its_new_first_game() {
    let (_root, mut app) = sectioned();
    // Playtime grows with the names in b, so the most played is last.
    let mut cards = app.cards.clone();
    for card in &mut cards {
        if let Some(index) = card.name.strip_prefix("b-") {
            card.seconds = 60 * (index.parse::<i64>().unwrap() + 1);
        }
    }
    let _ = app.update(Message::Loaded(Ok(cards)));
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    press(&mut app, Named::ArrowRight);
    assert_eq!((middle(&app).as_str(), selected(&app)), ("[b]", "b-0"));
    let _ = app.update(Message::Sort(crate::sort_control::Event::FlipDirection));
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-5");
    let _ = app.update(Message::Sort(crate::sort_control::Event::FlipDirection));
    assert_eq!(selected(&app), "b-0");
    let _ = app.update(Message::Sort(crate::sort_control::Event::Pick(
        wineo_core::library::SortKey::Playtime,
    )));
    assert_eq!(middle(&app), "[b]");
    let places = app.grid_places();
    let first = places
        .strip
        .iter()
        .find_map(|stop| match stop {
            Stop::Collapsed { first, .. } => *first,
            Stop::Card(_) => None,
        })
        .map(|index| app.cards[index].name.clone());
    assert_eq!(app.selected, first);
    assert_ne!(
        selected(&app),
        "b-0",
        "the playtime sort moved b's first game"
    );
}

#[test]
fn a_grid_header_cursor_on_a_game_shown_elsewhere_becomes_its_card() {
    let (_root, mut app) = sectioned_with("b-3", "c");
    let _ = app.switch_layout(ViewLayout::Grid);
    select(&mut app, "b-3");
    collapse(&mut app, "b");
    assert_eq!(app.cursor, Some(Cursor::Header(tag("b"))));
    assert_eq!(selected(&app), "b-3");
    let _ = app.switch_layout(ViewLayout::Coverflow);
    let _ = app.update(Message::Strip(Event::Measured(WIDE)));
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0");
}

#[test]
fn selecting_a_game_from_a_page_leaves_the_card() {
    let (_root, mut app) = sectioned();
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "[b]");
    let _ = app.update(Message::ContextSettings("c-2".into()));
    assert_eq!(selected(&app), "c-2");
    assert_eq!(app.header_cursor(), None);
    assert_eq!(middle(&app), "c-2");
}

/// a-0 in a; b-0 in b and c; b-1 in b; c-1 in c when `other`; with a and
/// b collapsed, so the card for b sits beside what c shows.
fn card_and_its_game_elsewhere(other: bool) -> (tempfile::TempDir, App) {
    let (root, mut app) = boot();
    app.group = wineo_core::library::GroupBy::Tag;
    let mut games = vec![
        ("a-0", vec!["a"]),
        ("b-0", vec!["b", "c"]),
        ("b-1", vec!["b"]),
    ];
    if other {
        games.push(("c-1", vec!["c"]));
    }
    let cards = games
        .into_iter()
        .map(|(name, tags)| {
            let mut card = card(name, State::Inactive, 0);
            card.tags = tags.into_iter().map(str::to_owned).collect();
            card
        })
        .collect();
    let _ = app.update(Message::Loaded(Ok(cards)));
    in_coverflow(&mut app);
    collapse(&mut app, "a");
    collapse(&mut app, "b");
    press(&mut app, Named::Home);
    press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0");
    (root, app)
}

fn pick(app: &mut App) {
    let task = app.update(Message::Random(crate::random_pick::Event::Pick));
    for message in crate::sort_control::tests::answers(app, task) {
        let _ = app.update(message);
    }
}

#[test]
fn r_on_a_card_counts_nothing_as_current() {
    let (_root, app) = card_and_its_game_elsewhere(true);
    // b-0 is the card's game but also shows in c; it isn't skipped.
    let picks: std::collections::BTreeSet<String> = (0..64)
        .filter_map(|seed| app.random_choice(&mut fastrand::Rng::with_seed(seed)))
        .collect();
    assert_eq!(
        picks.into_iter().collect::<Vec<_>>(),
        ["b-0", "c-1"],
        "both shown games can come up"
    );
}

#[test]
fn r_on_a_card_lands_on_its_only_game_with_the_panel_open_or_shut() {
    for open in [true, false] {
        let (_root, mut app) = card_and_its_game_elsewhere(false);
        if open {
            app.panel_open = true;
        } else {
            let _ = app.update(Message::ClosePanel);
        }
        assert!(app.panel_hidden_by_card() || !open);
        pick(&mut app);
        assert_eq!(selected(&app), "b-0", "open {open}");
        assert_eq!(middle(&app), "b-0", "open {open}");
        assert!(!app.panel_hidden_by_card(), "open {open}");
        assert!(app.panel_open, "open {open}");
    }
}

#[test]
fn a_search_that_moves_the_selection_asks_no_large_cover_for_the_old_place() {
    let (_root, mut app) = with_art(20, Size::new(2400.0, 1400.0));
    select(&mut app, "game-07");
    let kind = app.cover_kind().expect("a large cover");
    app.loading.clear();
    let _ = app.update(Message::SearchChanged("me-1".into()));
    assert_eq!((selected(&app), app.strip.target()), ("game-10", 0));
    let covers: std::collections::BTreeSet<String> = app
        .loading
        .iter()
        .filter(|((_, held), _)| *held == kind)
        .map(|((file, _), _)| {
            file.path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    // Stop 7 of the new order is game-17: nothing for it or its neighbors.
    assert_eq!(
        covers.into_iter().collect::<Vec<_>>(),
        ["game-10", "game-11"]
    );
}

#[test]
fn picking_the_cards_game_by_name_shows_the_hidden_panel_instead_of_closing_it() {
    // b-0 also shows in c: the pick lands there with the panel on it.
    let (_root, mut app) = sectioned_with("b-0", "c");
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    press(&mut app, Named::ArrowRight);
    assert!(app.panel_open && app.panel_hidden_by_card());
    assert_eq!(selected(&app), "b-0");
    let _ = app.update(Message::OpenCard("b-0".into()));
    assert!(app.panel_open, "not closed");
    assert!(!app.panel_hidden_by_card());
    assert_eq!(middle(&app), "b-0");
    assert_eq!(app.selected_slot().unwrap().section(), &tag("c"));
    // Shown only in its collapsed section, it stays on the card with the
    // panel kept open for the next game.
    let (_root, mut app) = sectioned();
    collapse(&mut app, "b");
    select(&mut app, "a-5");
    press(&mut app, Named::ArrowRight);
    let _ = app.update(Message::OpenCard("b-0".into()));
    assert!(app.panel_open, "not closed");
    assert_eq!(middle(&app), "[b]");
}

#[test]
fn a_second_press_six_pixels_away_is_not_a_double_click() {
    for (offset, double) in [(6.0, false), (5.0, true)] {
        let (_root, mut app) = flat(10);
        let mut clock = crate::clock::Fake::start();
        select(&mut app, "game-04");
        let _ = app.update(Message::ClosePanel);
        app.panel_motion.snap(false);
        let mut window = crate::more_menu::tests::Window::new(&mut app);
        let point = cover_at(&mut window, &app, 4).center();
        assert!(!double_clicked(&press_at(
            &mut window,
            &mut app,
            point,
            &mut clock
        )));
        let second = Point::new(point.x + offset, point.y);
        assert_eq!(
            double_clicked(&press_at(&mut window, &mut app, second, &mut clock)),
            double,
            "{offset} px"
        );
    }
}

/// `flat(count)` with full motion, at rest on `game-{at}` with its panel
/// shut, and a clock that only moves when told to.
fn moving(count: usize, at: usize) -> (tempfile::TempDir, App, crate::clock::Fake) {
    let (root, mut app) = flat(count);
    let clock = crate::clock::Fake::start();
    select(&mut app, &format!("game-{at:02}"));
    let _ = app.update(Message::ClosePanel);
    app.strip.snap();
    let _ = app.update(Message::Strip(Event::Tick(
        app.strip.generation(),
        clock.now() + std::time::Duration::from_secs(1),
    )));
    app.motion.system_reduced = false;
    assert!(!app.strip.active());
    (root, app, clock)
}

/// A frame `ms` after the clock's now.
fn frame(app: &mut App, clock: &mut crate::clock::Fake, ms: u64) {
    clock.advance(std::time::Duration::from_millis(ms));
    let _ = app.update(Message::Strip(Event::Tick(
        app.strip.generation(),
        clock.now(),
    )));
}

#[test]
fn a_move_glides_to_its_stop_and_then_asks_for_no_more_frames() {
    let (_root, mut app, mut clock) = moving(20, 5);
    press(&mut app, Named::ArrowRight);
    assert_eq!(app.strip.target(), 6);
    assert_eq!(app.strip.position(), 5.0, "nothing moves before a frame");
    assert!(app.strip.active() && !app.strip.settled());
    frame(&mut app, &mut clock, 16);
    let early = app.strip.position();
    assert!(early > 5.0 && early < 6.0, "{early}");
    frame(&mut app, &mut clock, 50);
    assert!(app.strip.position() > early);
    frame(&mut app, &mut clock, 300);
    assert_eq!(app.strip.position(), 6.0);
    assert!(app.strip.settled());
    assert!(!app.strip.active(), "the title's fade ended first");
    // A frame after it rests changes nothing.
    let generation = app.strip.generation();
    frame(&mut app, &mut clock, 16);
    assert_eq!(
        (app.strip.position(), app.strip.generation()),
        (6.0, generation)
    );
}

#[test]
fn a_dropped_frame_skips_ahead_to_where_the_glide_would_be() {
    let clock = crate::clock::Fake::start();
    let start = clock.now();
    let mut smooth = Strip::default();
    let mut dropped = Strip::default();
    for strip in [&mut smooth, &mut dropped] {
        strip.size = WIDE;
        strip.go(8, false, None, start);
    }
    let at = |ms: u64| start + std::time::Duration::from_millis(ms);
    for ms in [16, 32, 48] {
        smooth.tick(smooth.generation(), at(ms));
    }
    dropped.tick(dropped.generation(), at(48));
    assert!((smooth.position() - dropped.position()).abs() < 1e-3);
    assert!(dropped.position() > 0.5, "{}", dropped.position());
}

#[test]
fn a_long_jump_swings_past_its_stop_by_a_fraction_of_a_cover_at_most() {
    let clock = crate::clock::Fake::start();
    let start = clock.now();
    let mut strip = Strip::default();
    strip.go(40, false, None, start);
    let mut furthest: f32 = 0.0;
    for ms in (5..=300).step_by(5) {
        strip.tick(
            strip.generation(),
            start + std::time::Duration::from_millis(ms),
        );
        furthest = furthest.max(strip.position());
    }
    assert!(furthest <= 40.0 + MAX_OVERSHOOT, "{furthest}");
    assert!(furthest > 39.0);
    assert_eq!(strip.position(), 40.0);
}

#[test]
fn a_held_key_glides_through_without_stopping_at_each_cover() {
    let (_root, mut app, mut clock) = moving(30, 2);
    let mut last = app.strip.position();
    for _ in 0..8 {
        press(&mut app, Named::ArrowRight);
        // Two frames between repeats, 30 ms apart.
        for _ in 0..2 {
            frame(&mut app, &mut clock, 15);
            let now = app.strip.position();
            assert!(now > last, "{now} after {last}");
            last = now;
        }
    }
    assert_eq!(app.strip.target(), 10);
    assert!(app.strip.position() < 10.0, "it trails the held key");
    frame(&mut app, &mut clock, 300);
    assert_eq!(app.strip.position(), 10.0);
    assert!(app.strip.settled());
}

#[test]
fn reduced_motion_snaps_the_strip_and_keeps_the_titles_crossfade() {
    let (_root, mut app, mut clock) = moving(20, 5);
    app.motion.system_reduced = true;
    let before = app.caption_at(&app.grid_places(), 5);
    press(&mut app, Named::ArrowRight);
    assert_eq!(app.strip.position(), 6.0);
    assert!(app.strip.settled());
    assert_eq!(
        app.strip.title().map(|(caption, _)| caption.clone()),
        before
    );
    assert_eq!(app.strip.title().map(|(_, progress)| *progress), Some(0.0));
    assert!(app.strip.active(), "frames for the fade");
    frame(&mut app, &mut clock, 75);
    let half = app.strip.title().map(|(_, progress)| *progress).unwrap();
    assert!((half - 0.5).abs() < 1e-3, "{half}");
    frame(&mut app, &mut clock, 75);
    assert!(app.strip.title().is_none());
    assert!(!app.strip.active());
}

#[test]
fn full_motion_crossfades_the_title_too() {
    let (_root, mut app, mut clock) = moving(20, 5);
    press(&mut app, Named::ArrowRight);
    assert!(app.strip.title().is_some());
    frame(&mut app, &mut clock, TITLE_FADE.as_millis() as u64);
    assert!(app.strip.title().is_none());
    assert!(app.strip.active(), "still gliding");
}

#[test]
fn a_covered_strip_ends_its_glide_where_it_was_heading() {
    let (_root, mut app, mut clock) = moving(20, 5);
    press(&mut app, Named::End);
    frame(&mut app, &mut clock, 16);
    assert!(!app.strip.settled());
    let _ = app.update(Message::OpenSettings);
    assert!(app.settings.is_some());
    assert!(app.strip.settled());
    assert_eq!(app.strip.position(), 19.0);
    // A frame for the glide that ended is ignored.
    let stale = app.strip.generation().wrapping_sub(1);
    let _ = app.update(Message::Strip(Event::Tick(stale, clock.now())));
    assert_eq!(app.strip.position(), 19.0);
}

#[test]
fn switching_into_coverflow_shows_the_strip_on_its_stop_at_once() {
    let (_root, mut app, _clock) = moving(20, 2);
    let _ = app.switch_layout(ViewLayout::Grid);
    select(&mut app, "game-15");
    let _ = app.switch_layout(ViewLayout::Coverflow);
    assert_eq!(app.strip.target(), 15);
    assert_eq!(app.strip.position(), 15.0);
    assert!(app.strip.settled());
}

#[test]
fn side_covers_turn_toward_the_middle_and_narrow_as_they_turn() {
    let rest = geometry(10.0, 30, WIDE);
    let middle = cover(&rest, 10);
    assert_eq!(middle.tilt, 0.0);
    assert_eq!(cover(&rest, 9).tilt, -1.0);
    assert_eq!(cover(&rest, 13).tilt, 1.0);
    let flat = 330.0 * scale(1.0);
    assert_eq!(
        cover(&rest, 11).bounds.width,
        (flat * crate::tilt::WIDTH).round()
    );
    // Halfway between two stops, both are half turned, each its own way.
    let between = geometry(10.5, 30, WIDE);
    assert_eq!(cover(&between, 10).tilt, -0.5);
    assert_eq!(cover(&between, 11).tilt, 0.5);
    let half = cover(&between, 10).bounds.width;
    let full = (330.0 * scale(0.5) * crate::tilt::WIDTH).round();
    assert!(half > full, "{half} > {full}");
}

fn tilts_named(app: &App) -> Vec<(String, Tilt, bool)> {
    let mut named: Vec<_> = app
        .strip_tilts()
        .into_iter()
        .map(|((file, kind), _, tilt)| {
            let name = file
                .path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (name, tilt, matches!(kind, artwork::Kind::Cover(_)))
        })
        .collect();
    named.sort_by(|a, b| a.0.cmp(&b.0));
    named
}

#[test]
fn the_strip_wants_each_side_cover_tilted_its_way_and_the_neighbors_from_their_large_cover() {
    let (_root, mut app) = with_art(20, Size::new(2400.0, 1400.0));
    select(&mut app, "game-10");
    let tilts = tilts_named(&app);
    // Six each way, but the middle, and the neighbors from their grid
    // poster too until their large warp is here.
    assert_eq!(tilts.len(), 14, "{tilts:?}");
    assert!(tilts.iter().all(|(name, _, _)| name != "game-10"));
    for (name, tilt, large) in &tilts {
        let stop: usize = name["game-".len()..].parse().unwrap();
        assert_eq!(*tilt == Tilt::Left, stop < 10, "{name}");
        assert!(!large || stop.abs_diff(10) == 1, "{name}");
    }
    let kind = app.cover_kind().unwrap();
    for (name, tilt) in [("game-09", Tilt::Left), ("game-11", Tilt::Right)] {
        let warp = image::Handle::from_rgba(1, 1, vec![0; 4]);
        app.images
            .insert_tilted((art_of(&app, name), kind), false, tilt, warp);
    }
    let tilts = tilts_named(&app);
    assert_eq!(tilts.len(), 12, "{tilts:?}");
    for (name, _, large) in &tilts {
        let stop: usize = name["game-".len()..].parse().unwrap();
        assert_eq!(*large, stop.abs_diff(10) == 1, "{name}");
    }
    // With no large cover at this size, the neighbors warp from the grid's.
    resize(&mut app, Size::new(900.0, 600.0));
    assert!(tilts_named(&app).iter().all(|(_, _, large)| !large));
}

/// Gives every game solid red grid art, as if decoded.
fn red_posters(app: &mut App) {
    for card in app.cards.clone() {
        let key = (card.art.clone().unwrap(), artwork::Kind::Grid);
        app.images.insert(
            key,
            false,
            image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495)),
        );
    }
}

/// Gives each named game's red grid poster its warp turned `tilt`'s way,
/// as if made before its cover came on screen.
fn red_warps(app: &mut App, names: &[&str], tilt: Tilt) {
    let flat = image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495));
    for name in names {
        let key = (art_of(app, name), artwork::Kind::Grid);
        let warp = crate::tilt::warp(&flat, tilt).unwrap();
        app.images.insert_tilted(key, false, tilt, warp);
    }
}

/// Neither red art nor its warp: a blank card or nothing.
fn not_red(color: [u8; 4]) -> bool {
    color[0] <= color[2] + 10
}

fn warping_names(app: &App) -> std::collections::BTreeSet<String> {
    app.warping
        .iter()
        .map(|((file, _), _, _)| {
            file.path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn a_warp_waits_for_its_flat_art_and_then_starts() {
    let (_root, mut app) = with_art(20, Size::new(2400.0, 1400.0));
    red_posters(&mut app);
    select(&mut app, "game-10");
    let warping = warping_names(&app);
    // Every side cover warps its grid poster, the neighbors too while
    // their large covers decode; the large warps wait for those.
    for name in ["game-08", "game-09", "game-11", "game-12"] {
        assert!(warping.contains(name), "{name}: {warping:?}");
    }
    let kind = app.cover_kind().unwrap();
    assert!(app.warping.iter().all(|((_, held), _, _)| *held != kind));
    let key = (art_of(&app, "game-11"), kind);
    let _ = app.update(Message::ArtLoaded(
        key.clone(),
        false,
        Ok(image::Handle::from_rgba(480, 720, vec![0; 480 * 720 * 4])),
    ));
    assert!(app.warping.contains(&(key, false, Tilt::Right)));
}

#[test]
fn at_rest_a_neighbor_waiting_on_its_large_warp_shows_its_grid_warp_first() {
    let (_root, mut app) = with_art(9, WIDE);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    frame(&mut app, &mut clock, 200);
    // Snapped there, as reduced motion does, with nothing warped yet.
    app.warping.clear();
    let _ = app.load_art_now();
    let grid = (art_of(&app, "game-05"), artwork::Kind::Grid);
    let large = (
        art_of(&app, "game-05"),
        app.cover_kind().expect("a large cover"),
    );
    assert!(app.warping.contains(&(grid.clone(), false, Tilt::Right)));
    assert!(!app.warping.contains(&(large.clone(), false, Tilt::Right)));
    let flat = image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495));
    let _ = app.update(Message::ArtWarped(
        grid.clone(),
        false,
        Tilt::Right,
        crate::tilt::warp(&flat, Tilt::Right),
    ));
    // Kept, and faded in over the blank card it replaces.
    assert!(app.images.contains_tilted(&grid, false, Tilt::Right));
    assert_eq!(app.warp_shown(&grid.0, Tilt::Right), 0.0);
    assert!(app.strip.active());
    frame(&mut app, &mut clock, 200);
    assert!(!app.strip.active());
    // The large warp, once its cover decodes, takes over without a fade.
    let _ = app.update(Message::ArtLoaded(
        large.clone(),
        false,
        Ok(image::Handle::from_rgba(480, 720, vec![0; 480 * 720 * 4])),
    ));
    assert!(app.warping.contains(&(large.clone(), false, Tilt::Right)));
    let _ = app.update(Message::ArtWarped(
        large.clone(),
        false,
        Tilt::Right,
        crate::tilt::warp(&flat, Tilt::Right),
    ));
    assert!(app.images.contains_tilted(&large, false, Tilt::Right));
    assert_eq!(app.warp_shown(&grid.0, Tilt::Right), 1.0);
    assert!(!app.strip.active());
    // With it here, the grid one is no longer wanted.
    let _ = app.load_art_now();
    assert!(!app.visible_tilts.contains(&(grid, Tilt::Right)));
    assert!(app.visible_tilts.contains(&(large, Tilt::Right)));
}

#[test]
fn a_warp_for_a_cover_no_longer_near_the_middle_is_dropped() {
    let (_root, mut app) = with_art(30, Size::new(2400.0, 1400.0));
    red_posters(&mut app);
    select(&mut app, "game-10");
    let wanted = (art_of(&app, "game-12"), artwork::Kind::Grid);
    let stale = (art_of(&app, "game-25"), artwork::Kind::Grid);
    let warped = || Some(image::Handle::from_rgba(1, 1, vec![0; 4]));
    let _ = app.update(Message::ArtWarped(
        stale.clone(),
        false,
        Tilt::Right,
        warped(),
    ));
    assert!(!app.images.contains_tilted(&stale, false, Tilt::Right));
    // The wrong way round for where it sits is stale too.
    let _ = app.update(Message::ArtWarped(
        wanted.clone(),
        false,
        Tilt::Left,
        warped(),
    ));
    assert!(!app.images.contains_tilted(&wanted, false, Tilt::Left));
    let _ = app.update(Message::ArtWarped(
        wanted.clone(),
        false,
        Tilt::Right,
        warped(),
    ));
    assert!(app.images.contains_tilted(&wanted, false, Tilt::Right));
    assert!(!app.warping.contains(&(wanted, false, Tilt::Right)));
}

#[test]
fn nothing_large_is_queued_while_the_strip_glides_but_grid_warps_are() {
    let (_root, mut app) = with_art(30, Size::new(2400.0, 1400.0));
    red_posters(&mut app);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-05");
    app.motion.system_reduced = false;
    app.warping.clear();
    app.loading.clear();
    press(&mut app, Named::PageDown);
    assert!(!app.strip.settled());
    frame(&mut app, &mut clock, 16);
    // The grid warps six past where it's heading, done or under way.
    let far = format!("game-{:02}", app.strip.target() + 6);
    let far = (art_of(&app, &far), artwork::Kind::Grid);
    assert!(
        app.images.contains_tilted(&far, false, Tilt::Right)
            || app.warping.contains(&(far, false, Tilt::Right)),
        "{:?}",
        warping_names(&app)
    );
    let kind = app.cover_kind().unwrap();
    assert!(app.loading.iter().all(|((_, held), _)| *held != kind));
    assert!(app.warping.iter().all(|((_, held), _, _)| *held != kind));
    frame(&mut app, &mut clock, 300);
    assert!(app.strip.settled());
    assert!(app.loading.iter().any(|((_, held), _)| *held == kind));
    // Resting, the neighbors want their large warps, which start once
    // their covers decode.
    let target = app.strip.target();
    for (stop, tilt) in [(target - 1, Tilt::Left), (target + 1, Tilt::Right)] {
        let large = (art_of(&app, &format!("game-{stop:02}")), kind);
        assert!(app.visible_tilts.contains(&(large.clone(), tilt)), "{stop}");
        let _ = app.update(Message::ArtLoaded(
            large.clone(),
            false,
            Ok(image::Handle::from_rgba(480, 720, vec![0; 480 * 720 * 4])),
        ));
        assert!(app.warping.contains(&(large, false, tilt)), "{stop}");
    }
}

#[test]
fn a_tilted_cover_draws_its_warp_with_the_far_corners_clear() {
    let (_root, mut app) = with_art(9, WIDE);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    // The covers around it are warped; it waits on its own.
    red_warps(&mut app, &["game-00", "game-01", "game-03"], Tilt::Left);
    let geometry = geometry(4.0, 9, WIDE);
    let left = cover(&geometry, 2).bounds;
    let render = |app: &App| {
        let mut element = app.strip_view();
        crate::layout_probe::render(&mut element, WIDE)
    };
    // Until its warp arrives it's a blank card in the same trapezoid,
    // never its flat art: the far top corner is already clear.
    let corner = Point::new(left.x + 2.0, left.y + 2.0);
    let face = Point::new(left.x + left.width * 0.25, left.center_y());
    assert!(!cover(&geometry, 3).bounds.contains(face));
    let pixels = render(&app);
    assert_eq!(pixel(&pixels, corner), pixel(&pixels, Point::new(5.0, 5.0)));
    let blank = pixel(&pixels, face);
    assert!(blank[3] == 255 && not_red(blank), "{blank:?}");
    let flat = image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495));
    let warp = crate::tilt::warp(&flat, Tilt::Left).unwrap();
    app.images.insert_tilted(
        (art_of(&app, "game-02"), artwork::Kind::Grid),
        false,
        Tilt::Left,
        warp,
    );
    let pixels = render(&app);
    let background = pixel(&pixels, Point::new(5.0, 5.0));
    assert_eq!(
        pixel(&pixels, corner),
        background,
        "the trapezoid leaves it clear"
    );
    // Where that clear corner crosses the bounds of the cover behind it,
    // turned too, nothing shows: neither draws its square, behind or over
    // the warp.
    let behind = cover(&geometry, 1).bounds;
    let over = Point::new(left.x + 2.0, behind.y + 3.0);
    assert!(behind.contains(over) && over.y < left.y + left.height * crate::tilt::INSET);
    assert_eq!(pixel(&pixels, over), background);
    // Its near top corner and its middle are art, dimmed.
    let near = pixel(&pixels, Point::new(left.x + left.width - 3.0, left.y + 3.0));
    assert!(near[0] > background[0] + 40, "{near:?}");
    assert!(pixel(&pixels, left.center())[0] > background[0] + 40);
}

#[test]
fn a_blank_card_shows_its_title_and_an_edge_like_a_name_card() {
    let (_root, mut app) = with_art(9, WIDE);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    red_warps(&mut app, &["game-00", "game-01", "game-03"], Tilt::Left);
    let geometry = geometry(4.0, 9, WIDE);
    let b = cover(&geometry, 2).bounds;
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    let card = pixel(
        &pixels,
        Point::new(b.x + b.width * 0.25, b.y + b.height * 0.2),
    );
    // Its far edge, a hairline apart from the card.
    let edge = pixel(&pixels, Point::new(b.x.floor(), b.center_y()));
    let inside = pixel(&pixels, Point::new(b.x.floor() + 3.0, b.center_y()));
    assert_eq!(inside, card);
    // Lighter, where the card alone would only blend into the darker
    // background.
    assert!(
        (0..3).all(|channel| edge[channel] > card[channel] + 5),
        "edge {edge:?}, card {card:?}"
    );
    // Its title, lighter than the card, down its middle.
    let x = (b.x + b.width * 0.4) as usize;
    let title = (b.y as usize..(b.y + b.height) as usize)
        .filter(|&y| pixels[(y * WIDE.width as usize + x) * 4] > card[0] + 30)
        .count();
    assert!(title > 0, "the title shows");
}

#[test]
fn a_name_card_has_the_blank_cards_edge() {
    let (_root, mut app) = flat(9);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    let b = cover(&geometry(4.0, 9, WIDE), 2).bounds;
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    // Below the titles, its own and the one behind it.
    let y = b.y + b.height * 0.75;
    let edge = pixel(&pixels, Point::new(b.x.floor(), y));
    let card = pixel(&pixels, Point::new(b.x.floor() + 3.0, y));
    assert!(
        (0..3).all(|channel| edge[channel] > card[channel] + 5),
        "edge {edge:?}, card {card:?}"
    );
}

#[test]
fn a_cover_tilted_right_leaves_its_far_corners_clear_too() {
    let (_root, mut app) = with_art(9, WIDE);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    // Its nearer neighbor, drawn over its near edge, is warped too.
    red_warps(&mut app, &["game-05"], Tilt::Right);
    let flat = image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495));
    app.images.insert_tilted(
        (art_of(&app, "game-06"), artwork::Kind::Grid),
        false,
        Tilt::Right,
        crate::tilt::warp(&flat, Tilt::Right).unwrap(),
    );
    let right = cover(&geometry(4.0, 9, WIDE), 6).bounds;
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    // Nothing behind the warp fills the corners it leaves clear, top or
    // bottom, so the covers behind show there: down to 6% of the height,
    // well past where an evenly scaled square shape would stop.
    let far = right.x + right.width - 3.0;
    let deep = right.height * 0.06;
    for y in [right.y + deep, right.y + right.height - deep] {
        assert_eq!(pixel(&pixels, Point::new(far, y))[3], 0, "at {y}");
    }
    let near = pixel(&pixels, Point::new(right.x + 3.0, right.y + 3.0));
    assert!(near[0] > 100, "{near:?}");
}

#[test]
fn a_far_cover_still_without_its_warp_is_an_evenly_dim_blank_card_mid_glide() {
    let (_root, mut app) = with_art(20, WIDE);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-05");
    let _ = app.update(Message::ClosePanel);
    app.motion.system_reduced = false;
    // Flat art only, as for covers whose warps haven't come back yet: the
    // strip moves without running the warps a key press would queue.
    red_posters(&mut app);
    app.strip.go(4, false, None, clock.now());
    frame(&mut app, &mut clock, 16);
    let position = app.strip.position();
    assert!(position > 4.0 && position < 5.0, "{position}");
    let geometry = geometry(position, 20, WIDE);
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    // The farthest on each side, fading in or out at the strip's ends.
    for (stop, far_left) in [(0, true), (9, false)] {
        let far = cover(&geometry, stop);
        assert!(far.opacity > 0.0 && far.opacity < 0.4, "{far:?}");
        assert_eq!(far.tilt.abs(), 1.0);
        let b = far.bounds;
        let x = if far_left {
            b.x + 2.0
        } else {
            b.x + b.width - 3.0
        };
        // Turned, it's a blank card in its trapezoid, not its flat art:
        // the far corner is clear, and no red shows on its far edge.
        let corner = pixel(&pixels, Point::new(x, b.y + 2.0));
        let edge = pixel(&pixels, Point::new(x, b.center_y()));
        assert_eq!(corner[3], 0, "stop {stop}: {corner:?}");
        assert!(edge[3] == 255 && not_red(edge), "stop {stop}: {edge:?}");
        assert!(edge[0] < 60, "dimmed: {edge:?}");
        // Nor does it reach past its bounds.
        let outside = if far_left {
            b.x - 3.0
        } else {
            b.x + b.width + 2.0
        };
        assert_eq!(pixel(&pixels, Point::new(outside, b.center_y()))[3], 0);
    }
}

#[test]
fn a_name_card_and_a_sections_stack_tilt_like_a_cover() {
    let (_root, mut app) = sectioned();
    collapse(&mut app, "a");
    select(&mut app, "b-1");
    let _ = app.update(Message::ClosePanel);
    // [a], b-0 to b-5, c-0 to c-5, with b-1 in the middle.
    assert_eq!(middle(&app), "b-1");
    let count = app.grid_places().strip.len();
    let mut element = app.strip_view();
    let strip =
        crate::layout_probe::bounds_at(&crate::layout_probe::layout(&mut element, WIDE), &[1]);
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    let geometry = geometry(app.strip.position(), count, strip.size());
    let at = |stop| cover(&geometry, stop).bounds + iced::Vector::new(strip.x, strip.y);
    // b-2's name card, right of the middle: its far top corner is clear
    // and its near one is card.
    let right = at(3);
    let far = pixel(
        &pixels,
        Point::new(right.x + right.width - 3.0, right.y + 2.0),
    );
    assert_eq!(far[3], 0, "{far:?}");
    assert_eq!(
        pixel(&pixels, Point::new(right.x + 3.0, right.y + 3.0))[3],
        255
    );
    // Its name stays in the card, clear of the slanted edges.
    let name = (right.y as usize..(right.y + right.height) as usize)
        .filter(|&y| {
            let x = right.center_x() as usize;
            let index = (y * WIDE.width as usize + x) * 4;
            // The muted text is lighter than the card around it.
            pixels[index] > pixel(&pixels, Point::new(right.x + 3.0, right.y + 3.0))[0] + 30
        })
        .count();
    assert!(name > 0, "the name shows");
    // [a]'s card two left, and the back card of the stack behind it.
    let card = at(0);
    let offset = card.width * crate::coverflow_widget::STACK_OFFSET * 2.0;
    let back = card + iced::Vector::new(offset, -offset);
    for corner in [
        Point::new(card.x + 2.0, card.y + 2.0),
        Point::new(back.x + 2.0, back.y + 2.0),
    ] {
        assert_eq!(pixel(&pixels, corner)[3], 0, "{corner:?}");
    }
    let top = Point::new(back.x + back.width * 0.5, back.y + back.height * 0.06);
    assert_eq!(pixel(&pixels, top)[3], 255, "the stack shows above it");
}

#[test]
fn a_glide_warps_the_covers_it_brings_in_but_nothing_large() {
    let (_root, mut app) = with_art(30, Size::new(2400.0, 1400.0));
    select(&mut app, "game-05");
    let _ = app.update(Message::ClosePanel);
    app.motion.system_reduced = false;
    red_posters(&mut app);
    // What resting there queued never ran; only the glide's work counts.
    app.loading.clear();
    app.warping.clear();
    let _ = app.update(Message::KeyWithFocus(
        Key::Named(Named::ArrowRight),
        Modifiers::empty(),
        iced::event::Status::Ignored,
        false,
    ));
    assert!(!app.strip.settled());
    let grid = |name: &str| (art_of(&app, name), artwork::Kind::Grid);
    let queued = |name: &str, tilt| app.warping.contains(&(grid(name), false, tilt));
    // Six past the new middle each way, before they're on screen.
    assert!(queued("game-12", Tilt::Right));
    assert!(queued("game-00", Tilt::Left));
    assert!(!queued("game-13", Tilt::Right), "seven out isn't");
    // The middle to be, still right of where the strip is drawn.
    assert!(queued("game-06", Tilt::Right));
    // Its neighbors warp from their grid posters while it glides, and
    // nothing large decodes or warps until it rests.
    assert!(queued("game-05", Tilt::Left) && queued("game-07", Tilt::Right));
    let kind = app.cover_kind().expect("a large cover");
    assert!(app.loading.iter().all(|((_, held), _)| *held != kind));
    assert!(app.warping.iter().all(|((_, held), _, _)| *held != kind));
    // Its result is kept, and here before the cover shows, it won't fade.
    let far = grid("game-12");
    let flat = image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495));
    let _ = app.update(Message::ArtWarped(
        far.clone(),
        false,
        Tilt::Right,
        crate::tilt::warp(&flat, Tilt::Right),
    ));
    assert!(app.images.contains_tilted(&far, false, Tilt::Right));
    assert_eq!(app.warp_shown(&far.0, Tilt::Right), 1.0);
}

#[test]
fn a_warp_that_arrives_for_a_cover_on_screen_fades_in_over_its_blank_card() {
    let (_root, mut app) = with_art(9, WIDE);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    // The title's crossfade done, nothing asks for frames.
    frame(&mut app, &mut clock, 200);
    assert!(!app.strip.active());
    let geometry = geometry(4.0, 9, WIDE);
    let left = cover(&geometry, 2).bounds;
    let corner = Point::new(left.x + 2.0, left.y + 2.0);
    let face = Point::new(left.x + left.width * 0.25, left.center_y());
    assert!(!cover(&geometry, 3).bounds.contains(face));
    let render = |app: &App| {
        let mut element = app.strip_view();
        crate::layout_probe::render(&mut element, WIDE)
    };
    let blank = pixel(&render(&app), face);
    assert!(not_red(blank), "{blank:?}");
    let key = (art_of(&app, "game-02"), artwork::Kind::Grid);
    let flat = image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495));
    let warp = crate::tilt::warp(&flat, Tilt::Left);
    let _ = app.update(Message::ArtWarped(key.clone(), false, Tilt::Left, warp));
    assert!(app.images.contains_tilted(&key, false, Tilt::Left));
    assert!(app.strip.active(), "frames come while it fades");
    // Just arrived, the blank card still shows, in the trapezoid.
    let art = &art_of(&app, "game-02");
    assert_eq!(app.warp_shown(art, Tilt::Left), 0.0);
    let pixels = render(&app);
    assert_eq!(pixel(&pixels, face), blank);
    assert_eq!(pixel(&pixels, corner)[3], 0);
    frame(&mut app, &mut clock, 75);
    let pixels = render(&app);
    let half = pixel(&pixels, face);
    assert!(half[0] > blank[0] + 20, "fading: {half:?}");
    assert_eq!(pixel(&pixels, corner)[3], 0);
    frame(&mut app, &mut clock, 80);
    assert_eq!(app.warp_shown(art, Tilt::Left), 1.0);
    assert!(!app.strip.active(), "no frames once it's in");
    let pixels = render(&app);
    let full = pixel(&pixels, face);
    assert!(full[0] > half[0] + 20, "in: {full:?}");
    assert_eq!(pixel(&pixels, corner)[3], 0);
    // A sharper warp taking over from one already drawn doesn't fade.
    let neighbor = art_of(&app, "game-05");
    app.images.insert_tilted(
        (neighbor.clone(), artwork::Kind::Grid),
        false,
        Tilt::Right,
        crate::tilt::warp(&flat, Tilt::Right).unwrap(),
    );
    let large = (neighbor.clone(), app.cover_kind().expect("a large cover"));
    let _ = app.update(Message::ArtWarped(
        large.clone(),
        false,
        Tilt::Right,
        crate::tilt::warp(&flat, Tilt::Right),
    ));
    assert!(app.images.contains_tilted(&large, false, Tilt::Right));
    assert_eq!(app.warp_shown(&neighbor, Tilt::Right), 1.0);
    assert!(!app.strip.active());
}

/// Presses `named` and leaves the work it queues undone.
fn key_down(app: &mut App, named: Named) {
    let _ = app.update(Message::KeyWithFocus(
        Key::Named(named),
        Modifiers::empty(),
        iced::event::Status::Ignored,
        false,
    ));
}

/// The stop of each game `keys` names, in their order.
fn stops_of(keys: &[(ArtKey, bool)]) -> Vec<usize> {
    keys.iter()
        .map(|((file, _), _)| {
            let name = file.path.file_stem().unwrap().to_string_lossy();
            name["game-".len()..].parse().unwrap()
        })
        .collect()
}

#[test]
fn a_long_glide_warps_the_covers_it_leaves_and_passes_both_ways() {
    let (_root, mut app) = with_art(40, WIDE);
    select(&mut app, "game-05");
    let _ = app.update(Message::ClosePanel);
    app.motion.system_reduced = false;
    red_posters(&mut app);
    app.loading.clear();
    app.warping.clear();
    key_down(&mut app, Named::PageDown);
    let target = app.strip.target();
    assert!(
        target > 5 + 6,
        "farther than the target's own window: {target}"
    );
    assert!(!app.strip.settled());
    // From six behind where it set out to six past where it lands, each
    // turned left if it's ever left of the middle on the way and right if
    // it's ever right of it: the old middle and those it passes, both.
    let mut wanted = Vec::new();
    for stop in 0..=target + 6 {
        let name = format!("game-{stop:02}");
        if stop < target {
            wanted.push((name.clone(), Tilt::Left, false));
        }
        if stop > 5 {
            wanted.push((name, Tilt::Right, false));
        }
    }
    let mut tilts = tilts_named(&app);
    tilts.sort_by(|a, b| (&a.0, a.1 == Tilt::Right).cmp(&(&b.0, b.1 == Tilt::Right)));
    assert_eq!(tilts, wanted);
    let grid = |name: &str| (art_of(&app, name), artwork::Kind::Grid);
    for name in ["game-05", "game-06", "game-07"] {
        assert!(
            app.warping.contains(&(grid(name), false, Tilt::Left)),
            "{name}"
        );
    }
    // Nearest where it's drawn first, the way it's heading before behind.
    assert_eq!(stops_of(&app.strip_art())[..3], [5, 6, 4]);
}

/// 2000 games with art: `library_at(2000, at)`.
fn huge_at(at: usize) -> (tempfile::TempDir, App) {
    library_at(2000, at)
}

/// `count` games with art, named with four digits so the strip's order is
/// the names', resting on `game-{at}` in full motion with the panel shut.
fn library_at(count: usize, at: usize) -> (tempfile::TempDir, App) {
    let (root, mut app) = boot();
    let cards = (0..count)
        .map(|index| art_card(&format!("game-{index:04}")))
        .collect();
    let _ = app.update(Message::Loaded(Ok(cards)));
    let _ = app.switch_layout(ViewLayout::Coverflow);
    let _ = app.update(Message::Strip(Event::Measured(WIDE)));
    select(&mut app, &format!("game-{at:04}"));
    let _ = app.update(Message::ClosePanel);
    app.motion.system_reduced = false;
    (root, app)
}

#[test]
fn a_jump_across_a_huge_library_holds_only_whats_near_each_end() {
    let (_root, mut app) = huge_at(5);
    let mut clock = crate::clock::Fake::start();
    key_down(&mut app, Named::End);
    assert_eq!(app.strip.target(), 1999);
    // What's on screen and six more ahead where it sets out, and six
    // around where it lands: no more than a short jump holds.
    let held = |app: &App| {
        let keys = app.strip_art();
        let stops = stops_of(&keys);
        assert_eq!(
            stops.iter().collect::<std::collections::HashSet<_>>().len(),
            stops.len()
        );
        assert!(app.strip_tilts().len() <= 2 * stops.len());
        stops
    };
    let mut stops = held(&app);
    assert_eq!(stops[..3], [5, 6, 4]);
    stops.sort_unstable();
    let ahead = NEIGHBORS + 1 + PREWARM;
    let wanted: Vec<usize> = (0..=5 + ahead).chain(1999 - PREWARM..=1999).collect();
    assert_eq!(stops, wanted);
    // Partway, everything on screen then is held, and still that few.
    frame(&mut app, &mut clock, 48);
    let position = app.strip.position();
    assert!(position > 100.0 && position < 1900.0, "{position}");
    let stops = held(&app);
    // One more each end where it sits between two stops.
    assert!(stops.len() <= wanted.len() + 2, "{}", stops.len());
    for stop in 0..2000usize {
        if (stop as f32 - position).abs() < NEIGHBORS as f32 + 1.0 {
            assert!(stops.contains(&stop), "{stop} at {position}");
        }
    }
}

/// The grid posters `app` holds for the strip, by stop.
fn held_stops(app: &App) -> Vec<usize> {
    let keys: Vec<(ArtKey, bool)> = app
        .visible_art
        .iter()
        .filter(|(_, kind)| *kind == artwork::Kind::Grid)
        .map(|key| (key.clone(), false))
        .collect();
    stops_of(&keys)
}

/// A key nobody wants, which any new ask for the strip's art replaces.
fn art_marker() -> ArtKey {
    (
        crate::tests::art_file("/tmp/game-9999.png", 1),
        artwork::Kind::Grid,
    )
}

#[test]
fn the_art_held_follows_a_glide_asking_once_per_stop_crossed() {
    let (_root, mut app) = library_at(30, 5);
    let mut clock = crate::clock::Fake::start();
    key_down(&mut app, Named::PageDown);
    let target = app.strip.target();
    assert!(target > 5 + PREWARM, "{target}");
    let marker = art_marker();
    let (mut asked_at, mut asks) = (5.0, 0);
    for _ in 0..200 {
        app.visible_art.insert(marker.clone());
        frame(&mut app, &mut clock, 4);
        if app.strip.settled() {
            break;
        }
        let position = app.strip.position();
        let stop = position.floor();
        assert!(app.strip.speed() <= FLY_BY, "slow enough to see");
        let fresh = !app.visible_art.contains(&marker);
        assert_eq!(fresh, stop != asked_at, "at {position}");
        if fresh {
            (asked_at, asks) = (stop, asks + 1);
        }
        // What it holds starts six behind where it's drawn now, not where
        // it set out, and covers everything on screen.
        let held = held_stops(&app);
        let behind = (stop as usize).saturating_sub(PREWARM);
        assert_eq!(held.iter().min(), Some(&behind), "at {position}");
        for on in 0..30usize {
            if (on as f32 - position).abs() < NEIGHBORS as f32 + 1.0 {
                assert!(held.contains(&on), "{on} at {position}: {held:?}");
            }
        }
    }
    assert!(app.strip.settled());
    assert!(asks >= target - 5 - 1, "asked {asks} times");
}

#[test]
fn a_jump_too_fast_to_see_queues_nothing_on_the_way_and_its_landing_at_rest() {
    let (_root, mut app) = huge_at(1994);
    let mut clock = crate::clock::Fake::start();
    key_down(&mut app, Named::Home);
    assert_eq!(app.strip.target(), 0);
    let marker = art_marker();
    let (mut fast, mut asked_at) = (0, 1994.0);
    for _ in 0..200 {
        app.visible_art.insert(marker.clone());
        let queued = app.loading.clone();
        frame(&mut app, &mut clock, 4);
        if app.strip.settled() {
            break;
        }
        let fresh = !app.visible_art.contains(&marker);
        let stop = app.strip.position().floor();
        if app.strip.speed() > FLY_BY {
            fast += 1;
            assert!(!fresh, "asked at {stop}");
            assert_eq!(app.loading, queued, "queued at {stop}");
        } else {
            // Slow again, it asks once for wherever it got to.
            assert_eq!(fresh, stop != asked_at, "at {stop}");
        }
        if fresh {
            asked_at = stop;
        }
    }
    assert!(app.strip.settled());
    assert!(fast > 10, "fast for {fast} frames");
    // Resting, its landing is queued: the posters around it, asked for
    // at the press, and the large covers of the middle and its neighbor.
    let kind = app.cover_kind().expect("a large cover");
    for stop in 0..=PREWARM {
        let grid = (
            art_of(&app, &format!("game-{stop:04}")),
            artwork::Kind::Grid,
        );
        assert!(app.loading.contains(&(grid, false)), "{stop}");
    }
    for stop in [0, 1] {
        let large = (art_of(&app, &format!("game-{stop:04}")), kind);
        assert!(app.loading.contains(&(large, false)), "{stop}");
    }
    // Little more than its two ends, not the thousands it passed.
    assert!(app.loading.len() < 64, "{}", app.loading.len());
}

#[test]
fn a_frame_left_over_from_an_earlier_glide_asks_for_no_art() {
    let (_root, mut app) = library_at(30, 5);
    let mut clock = crate::clock::Fake::start();
    key_down(&mut app, Named::PageDown);
    let stale = app.strip.generation();
    // Snapped, then gliding again: the first glide's frames may still come.
    app.strip.snap();
    key_down(&mut app, Named::PageDown);
    frame(&mut app, &mut clock, 16);
    frame(&mut app, &mut clock, 16);
    assert!(!app.strip.settled() && app.strip.generation() != stale);
    // Due to ask, as if it had just crossed a stop.
    app.strip.art_stop = None;
    let marker = art_marker();
    app.visible_art.insert(marker.clone());
    let _ = app.update(Message::Strip(Event::Tick(stale, clock.now())));
    assert!(app.visible_art.contains(&marker), "a stale frame asked");
    let current = app.strip.generation();
    let _ = app.update(Message::Strip(Event::Tick(current, clock.now())));
    assert!(
        !app.visible_art.contains(&marker),
        "a frame of this glide asks"
    );
}

#[test]
fn a_hairline_inset_never_goes_negative() {
    let inset = crate::coverflow_widget::inset;
    let tiny = inset(Rectangle::new(Point::new(5.0, 5.0), Size::new(1.0, 0.5)));
    assert_eq!(tiny.size(), Size::ZERO);
    let card = inset(Rectangle::new(Point::new(5.0, 5.0), Size::new(10.0, 20.0)));
    assert_eq!(
        card,
        Rectangle::new(Point::new(6.0, 6.0), Size::new(8.0, 18.0))
    );
}

#[test]
fn a_jump_back_across_a_huge_library_holds_the_same_mirrored() {
    let sorted = |mut stops: Vec<usize>| {
        stops.sort_unstable();
        stops
    };
    // Home from near the end: what's on screen and six more ahead, the
    // way it's heading, and six around where it lands.
    let (_root, mut app) = huge_at(1994);
    key_down(&mut app, Named::Home);
    assert_eq!(app.strip.target(), 0);
    let stops = stops_of(&app.strip_art());
    assert_eq!(stops[..3], [1994, 1993, 1995], "ahead before behind");
    let ahead = NEIGHBORS + 1 + PREWARM;
    let wanted: Vec<usize> = (0..=PREWARM).chain(1994 - ahead..=1999).collect();
    assert_eq!(sorted(stops), wanted);
    // PageUp from there: a page back, every stop between held.
    let (_root, mut app) = huge_at(1994);
    key_down(&mut app, Named::PageUp);
    let target = app.strip.target();
    assert_eq!(target, 1994 - app.covers_per_screen());
    let stops = stops_of(&app.strip_art());
    assert_eq!(stops[..3], [1994, 1993, 1995]);
    let wanted: Vec<usize> = (target - PREWARM..=1999).collect();
    assert_eq!(sorted(stops), wanted);
}

#[test]
fn a_cover_turned_mid_glide_without_its_warp_is_a_blank_card_its_warp_fades_over() {
    let (_root, mut app) = with_art(30, WIDE);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-05");
    let _ = app.update(Message::ClosePanel);
    app.motion.system_reduced = false;
    red_posters(&mut app);
    // The warps the press queues never come back yet.
    key_down(&mut app, Named::PageDown);
    frame(&mut app, &mut clock, 16);
    frame(&mut app, &mut clock, 16);
    let position = app.strip.position();
    let geometry = geometry(position, 30, WIDE);
    let old = cover(&geometry, 5);
    assert_eq!(old.tilt, -1.0, "the old middle, fully turned: {position}");
    let b = old.bounds;
    let face = Point::new(b.x + b.width * 0.25, b.center_y());
    let corner = Point::new(b.x + 2.0, b.y + 2.0);
    for nearer in [6, 7] {
        let nearer = cover(&geometry, nearer).bounds;
        assert!(!nearer.contains(face) && !nearer.contains(corner));
    }
    let render = |app: &App| {
        let mut element = app.strip_view();
        crate::layout_probe::render(&mut element, WIDE)
    };
    let pixels = render(&app);
    for point in [face, corner] {
        let seen = pixel(&pixels, point);
        assert!(not_red(seen), "flat art at {point:?}: {seen:?}");
    }
    assert_eq!(pixel(&pixels, face)[3], 255, "the blank card shows");
    // Its warp landing now fades in over the card; one for a cover off
    // screen is simply there when it comes on.
    let flat = image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495));
    let landed = |app: &mut App, name: &str, tilt| {
        let key = (art_of(app, name), artwork::Kind::Grid);
        let warp = crate::tilt::warp(&flat, tilt);
        let _ = app.update(Message::ArtWarped(key.clone(), false, tilt, warp));
        assert!(app.images.contains_tilted(&key, false, tilt), "{name}");
        key.0
    };
    let old = landed(&mut app, "game-05", Tilt::Left);
    let off = landed(&mut app, "game-20", Tilt::Right);
    assert!((20.0 - position) > NEIGHBORS as f32 + 1.0);
    assert_eq!(app.warp_shown(&old, Tilt::Left), 0.0);
    assert_eq!(app.warp_shown(&off, Tilt::Right), 1.0);
    let pixels = render(&app);
    assert!(not_red(pixel(&pixels, face)), "not popped in");
    frame(&mut app, &mut clock, 75);
    let shown = app.warp_shown(&old, Tilt::Left);
    assert!(shown > 0.0 && shown < 1.0, "{shown}");
}

#[test]
fn a_dim_side_cover_shows_the_background_through_it_not_the_cover_behind() {
    let (_root, mut app) = with_art(9, WIDE);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    red_warps(
        &mut app,
        &["game-00", "game-01", "game-02", "game-03"],
        Tilt::Left,
    );
    let geometry = geometry(4.0, 9, WIDE);
    let (behind, dim, nearer) = (
        cover(&geometry, 0).bounds,
        cover(&geometry, 1),
        cover(&geometry, 2).bounds,
    );
    assert!(dim.opacity < 1.0);
    let y = dim.bounds.center_y();
    // Over the cover behind it, and clear of it, and of the one in front.
    let over = Point::new(dim.bounds.x + 3.0, y);
    let clear = Point::new(behind.x + behind.width + 3.0, y);
    assert!(behind.contains(over) && !behind.contains(clear));
    assert!(dim.bounds.contains(clear) && !nearer.contains(clear));
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    assert_eq!(pixel(&pixels, over), pixel(&pixels, clear));
}

#[test]
fn a_single_step_lands_with_its_middle_flat_through_the_overshoot() {
    let (_root, mut app) = with_art(9, WIDE);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    red_warps(
        &mut app,
        &["game-00", "game-01", "game-02", "game-03"],
        Tilt::Left,
    );
    red_warps(&mut app, &["game-06", "game-07", "game-08"], Tilt::Right);
    // The cover it lands on is green, with its warp for the way it comes.
    let green = image::Handle::from_rgba(330, 495, [0, 200, 0, 255].repeat(330 * 495));
    let key = (art_of(&app, "game-05"), artwork::Kind::Grid);
    app.images.insert(key.clone(), false, green.clone());
    let warp = crate::tilt::warp(&green, Tilt::Right).unwrap();
    app.images
        .insert_tilted(key.clone(), false, Tilt::Right, warp);
    frame(&mut app, &mut clock, 200);
    app.motion.system_reduced = false;
    key_down(&mut app, Named::ArrowRight);
    assert_eq!(app.strip.target(), 5);
    // To the far end of its swing past the stop.
    let mut peak = app.strip.position();
    for _ in 0..200 {
        frame(&mut app, &mut clock, 4);
        let position = app.strip.position();
        if position < peak && peak > 5.0 {
            break;
        }
        peak = position;
    }
    let position = app.strip.position();
    assert!(position > 5.05, "swung past by {}", position - 5.0);
    let landed = cover(&geometry(position, 9, WIDE), 5);
    assert!(landed.tilt < -0.05, "{landed:?}");
    let mut element = app.strip_view();
    let pixels = crate::layout_probe::render(&mut element, WIDE);
    // Flat: its square corners are its own art, all four.
    let b = landed.bounds;
    for corner in [
        Point::new(b.x + 2.0, b.y + 2.0),
        Point::new(b.x + b.width - 3.0, b.y + 2.0),
        Point::new(b.x + 2.0, b.y + b.height - 3.0),
        Point::new(b.x + b.width - 3.0, b.y + b.height - 3.0),
    ] {
        let seen = pixel(&pixels, corner);
        assert!(seen[1] > 190 && seen[0] < 20, "{corner:?}: {seen:?}");
    }
    // Nor is it turned the other way ever wanted, so nothing fades in.
    assert!(!app.visible_tilts.contains(&(key.clone(), Tilt::Left)));
    assert!(!app.warping.contains(&(key.clone(), false, Tilt::Left)));
    assert!(
        !app.strip_tilts()
            .iter()
            .any(|(k, _, t)| *k == key && *t == Tilt::Left)
    );
}

#[test]
fn a_cover_is_flat_within_an_overshoot_and_all_trapezoid_from_0_3_out() {
    use crate::coverflow_widget::tilted_share;
    // Flat as far out as a landing swings, eased in over the next 0.15,
    // and all turned from 0.3 out.
    for tilt in [0.0, 0.01, -0.1, MAX_OVERSHOOT, -MAX_OVERSHOOT] {
        assert_eq!(tilted_share(tilt), 0.0, "{tilt}");
    }
    assert!((tilted_share(0.225) - 0.5).abs() < 1e-3);
    assert!(tilted_share(0.17) < 0.125 && tilted_share(-0.28) > 0.875);
    for tilt in [0.3, -0.5, 1.0, -3.0] {
        assert_eq!(tilted_share(tilt), 1.0, "{tilt}");
    }
    let (_root, mut app) = with_art(9, WIDE);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    red_warps(
        &mut app,
        &["game-00", "game-01", "game-02", "game-03"],
        Tilt::Left,
    );
    red_warps(
        &mut app,
        &["game-05", "game-06", "game-07", "game-08"],
        Tilt::Right,
    );
    // The middle is green, and its warp too.
    let green = image::Handle::from_rgba(330, 495, [0, 200, 0, 255].repeat(330 * 495));
    let key = (art_of(&app, "game-04"), artwork::Kind::Grid);
    app.images.insert(key.clone(), false, green.clone());
    let warp = crate::tilt::warp(&green, Tilt::Left).unwrap();
    app.images.insert_tilted(key, false, Tilt::Left, warp);
    frame(&mut app, &mut clock, 200);
    let render = |app: &App, at: Point| {
        let mut element = app.strip_view();
        pixel(&crate::layout_probe::render(&mut element, WIDE), at)
    };
    // At rest it's flat, its art filling its square corner.
    let b = cover(&geometry(4.0, 9, WIDE), 4).bounds;
    let corner = render(&app, Point::new(b.x + 3.0, b.y + 3.0));
    assert!(corner[1] > 150 && corner[0] < 60, "{corner:?}");
    // Halfway to the next stop, it's turned all the way: no rectangle of
    // its flat art fading around the trapezoid.
    app.motion.system_reduced = false;
    key_down(&mut app, Named::ArrowRight);
    for _ in 0..100 {
        if app.strip.position() >= 4.4 {
            break;
        }
        frame(&mut app, &mut clock, 4);
    }
    let position = app.strip.position();
    assert!(position < 4.75, "{position}");
    let turning = cover(&geometry(position, 9, WIDE), 4);
    assert!(turning.tilt.abs() < 0.75, "{turning:?}");
    let b = turning.bounds;
    let corner = render(&app, Point::new(b.x + 2.0, b.y + 2.0));
    assert!(corner[1] < 60, "{corner:?}");
    let inside = render(&app, b.center());
    assert!(inside[1] > 100, "its warp: {inside:?}");
}

#[test]
fn a_late_warp_blends_straight_from_the_card_without_dipping_toward_the_background() {
    let (_root, mut app) = with_art(9, WIDE);
    let mut clock = crate::clock::Fake::start();
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    frame(&mut app, &mut clock, 200);
    // A light card on the dark background, where a dip would show.
    app.palette.surface = iced::Color::from_rgb(0.9, 0.9, 0.9);
    let geometry = geometry(4.0, 9, WIDE);
    let left = cover(&geometry, 2).bounds;
    let face = Point::new(left.x + left.width * 0.25, left.center_y());
    assert!(!cover(&geometry, 3).bounds.contains(face));
    let render = |app: &App| {
        let mut element = app.strip_view();
        pixel(&crate::layout_probe::render(&mut element, WIDE), face)
    };
    let card = render(&app);
    let key = (art_of(&app, "game-02"), artwork::Kind::Grid);
    let flat = image::Handle::from_rgba(330, 495, [200, 0, 0, 255].repeat(330 * 495));
    let warp = crate::tilt::warp(&flat, Tilt::Left);
    let _ = app.update(Message::ArtWarped(key.clone(), false, Tilt::Left, warp));
    frame(&mut app, &mut clock, 75);
    assert_eq!(app.warp_shown(&key.0, Tilt::Left), 0.5);
    let half = render(&app);
    frame(&mut app, &mut clock, 80);
    let warp = render(&app);
    assert!(card[1] > 150 && warp[1] < 40, "{card:?} {warp:?}");
    // Halfway, half of each, and none of the dark background between.
    for channel in 0..3 {
        let mix = (u16::from(card[channel]) + u16::from(warp[channel])) / 2;
        assert!(
            u16::from(half[channel]).abs_diff(mix) <= 3,
            "{half:?}, not between {card:?} and {warp:?}"
        );
    }
}

#[test]
fn eviction_keeps_the_tilts_the_strip_wants_and_lets_others_go() {
    let (_root, mut app) = with_art(30, Size::new(2400.0, 1400.0));
    select(&mut app, "game-10");
    let wanted = (art_of(&app, "game-12"), artwork::Kind::Grid);
    let other = (art_of(&app, "game-25"), artwork::Kind::Grid);
    app.images = crate::art_cache::ArtCache::with_budget(4);
    let warped = || image::Handle::from_rgba(1, 1, vec![0; 4]);
    // The wanted one is the older, so only its protection keeps it.
    app.images
        .insert_tilted(wanted.clone(), false, Tilt::Right, warped());
    app.images
        .insert_tilted(other.clone(), false, Tilt::Right, warped());
    app.evict_art();
    assert!(app.images.contains_tilted(&wanted, false, Tilt::Right));
    assert!(!app.images.contains_tilted(&other, false, Tilt::Right));
}

#[test]
fn a_resize_asks_for_a_larger_cover_only_once_it_settles() {
    let (_root, mut app) = with_art(20, WIDE);
    select(&mut app, "game-10");
    let before = app.cover_kind().expect("a large cover");
    app.loading.clear();
    let larger = |app: &App| {
        app.loading
            .iter()
            .any(|((_, kind), _)| matches!(kind, artwork::Kind::Cover(_)) && *kind != before)
    };
    // A drag through two sizes asks for nothing larger yet.
    let _ = app.update(Message::Strip(Event::Measured(Size::new(2200.0, 1300.0))));
    let first = app.strip.resize_generation();
    let _ = app.update(Message::Strip(Event::Measured(Size::new(2400.0, 1400.0))));
    assert_eq!(app.cover_kind(), Some(before));
    assert!(!larger(&app));
    // The first step's wait ending is stale: the drag went on.
    let _ = app.update(Message::Strip(Event::ResizeSettled(first)));
    assert_eq!(app.cover_kind(), Some(before));
    assert!(!larger(&app));
    // The last one's settles it.
    let last = app.strip.resize_generation();
    let _ = app.update(Message::Strip(Event::ResizeSettled(last)));
    assert_ne!(app.cover_kind(), Some(before));
    assert!(larger(&app));
    // The strip itself took the new size at once all the same.
    assert_eq!(app.strip.size(), Size::new(2400.0, 1400.0));
}

#[test]
fn in_a_short_window_the_caption_lifts_clear_of_the_bars() {
    let bottom = 80.0;
    // Tall enough, nothing moves.
    assert_eq!(
        geometry_above(10.0, 30, WIDE, bottom),
        geometry(10.0, 30, WIDE)
    );
    // Short: the cover and caption lift, the cover keeping its size.
    let short = Size::new(1600.0, 420.0);
    let lifted = geometry_above(10.0, 30, short, bottom);
    let caption = lifted.caption;
    assert!(
        caption.y + caption.height <= short.height - bottom,
        "{caption:?}"
    );
    assert_eq!(
        cover(&lifted, 10).bounds.size(),
        cover(&geometry(10.0, 30, short), 10).bounds.size()
    );
    assert!(cover(&lifted, 10).bounds.y < cover(&geometry(10.0, 30, short), 10).bounds.y);
    // Shorter still, the cover shrinks to fit above them.
    let shorter = Size::new(1600.0, 330.0);
    let squeezed = geometry_above(10.0, 30, shorter, bottom);
    assert!(squeezed.caption.y + squeezed.caption.height <= shorter.height - bottom);
    assert!(cover(&squeezed, 10).bounds.y >= 0.0);
}

#[test]
fn the_marks_bar_lifts_the_strip_in_a_short_window() {
    let short = Size::new(1600.0, 420.0);
    let (_root, mut app) = with_art(9, short);
    select(&mut app, "game-04");
    let _ = app.update(Message::ClosePanel);
    red_posters(&mut app);
    let drawn = |app: &App| {
        let mut element = app.strip_view();
        crate::layout_probe::render(&mut element, short)
    };
    let pixel_at = |pixels: &[u8], point: Point| -> [u8; 4] {
        let index = (point.y as usize * short.width as usize + point.x as usize) * 4;
        pixels[index..index + 4].try_into().unwrap()
    };
    let flat = cover(&geometry(4.0, 9, short), 4).bounds;
    let below_lifted = Point::new(flat.center_x(), flat.y + flat.height - 3.0);
    assert!(
        pixel_at(&drawn(&app), below_lifted)[0] > 150,
        "the cover reaches here"
    );
    app.marked.insert("game-02".into());
    assert!(app.bar_room() > 0.0);
    let lifted = cover(&geometry_above(4.0, 9, short, app.bar_room()), 4).bounds;
    assert!(lifted.y + lifted.height < below_lifted.y);
    let seen = pixel_at(&drawn(&app), below_lifted);
    assert!(seen[0] < 100, "lifted off it: {seen:?}");
}

#[test]
fn a_log_left_open_on_the_cards_game_is_hidden_with_the_panel() {
    let (_root, mut app) = sectioned();
    select(&mut app, "b-0");
    app.log_view = true;
    assert!(app.panel_log_visible());
    collapse(&mut app, "b");
    assert_eq!(middle(&app), "[b]");
    assert_eq!(selected(&app), "b-0", "the same game, so the log stayed");
    assert!(app.log_view);
    assert!(!app.panel_log_visible());
    assert!(!app.library_overlay_open(), "the pad isn't held up by it");
    // Nor by the panel's other views, left open on that game.
    app.version = Some(crate::version_picker::Picker::for_test("b-0".into()));
    app.show_checkup_results("b-0");
    assert!(!app.version_visible());
    assert!(!app.checkup_visible());
    assert!(!app.library_overlay_open());
    app.version = None;
    // Esc falls through it, as it does past the hidden panel.
    let _ = app.update(Message::SearchChanged("-".into()));
    press(&mut app, Named::Escape);
    assert!(app.search.is_empty());
}

/// A poster `width` by `height` of opaque noise, so nothing about it is
/// cheaper to draw than real art.
fn noise(width: u32, height: u32, seed: u32) -> image::Handle {
    let mut state = seed.wrapping_mul(2_654_435_761) | 1;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..width * height {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let [r, g, b, _] = state.to_le_bytes();
        pixels.extend_from_slice(&[r, g, b, 255]);
    }
    image::Handle::from_rgba(width, height, pixels)
}

/// The tiny-skia frame time of a held slide through the strip at full
/// screen sizes: each frame builds the strip, lays it out, and draws it
/// with the CPU renderer, covers tilted and the middle's large cover in.
/// Only meaningful in an optimized build:
/// `cargo test -p wineo-gui --profile release-test frame_time -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, run optimized by hand"]
fn frame_time_of_a_held_slide_under_tiny_skia() {
    use std::time::{Duration, Instant};
    for size in [Size::new(2560.0, 1440.0), Size::new(1920.0, 1080.0)] {
        let (_root, mut app) = with_art(40, size);
        app.motion.system_reduced = false;
        let mut clock = crate::clock::Fake::start();
        select(&mut app, "game-05");
        let _ = app.update(Message::ClosePanel);
        app.panel_motion.snap(true);
        let kind = app.cover_kind();
        for (index, card) in app.cards.clone().iter().enumerate() {
            let art = card.art.clone().unwrap();
            let poster = noise(320, 480, index as u32 + 1);
            for tilt in [Tilt::Left, Tilt::Right] {
                let warp = crate::tilt::warp(&poster, tilt).unwrap();
                app.images
                    .insert_tilted((art.clone(), artwork::Kind::Grid), false, tilt, warp);
            }
            app.images
                .insert((art.clone(), artwork::Kind::Grid), false, poster);
            if let Some(kind) = kind {
                let artwork::Kind::Cover(height) = kind else {
                    unreachable!()
                };
                let height = u32::from(height);
                let large = noise(height * 2 / 3, height, index as u32);
                // The middle's neighbors settle on warps of the large
                // cover, so the frame measured draws those, not the small
                // grid ones. The slide passes every stop, so every card
                // has them.
                for tilt in [Tilt::Left, Tilt::Right] {
                    let warp = crate::tilt::warp(&large, tilt).unwrap();
                    app.images
                        .insert_tilted((art.clone(), kind), false, tilt, warp);
                }
                app.images.insert((art, kind), false, large);
            }
        }
        let mut renderer = crate::layout_probe::renderer();
        let mut times = Vec::new();
        for frame in 0..240 {
            // A held key repeats every 30 ms; frames come every 16.7 ms.
            if frame % 2 == 0 && app.strip.target() < 35 {
                press(&mut app, Named::ArrowRight);
            }
            clock.advance(Duration::from_micros(16_700));
            let _ = app.update(Message::Strip(Event::Tick(
                app.strip.generation(),
                clock.now(),
            )));
            let started = Instant::now();
            let mut element = app.strip_view();
            let _ = crate::layout_probe::render_with(&mut renderer, &mut element, size);
            if frame >= 30 {
                times.push(started.elapsed().as_secs_f64() * 1000.0);
            }
        }
        times.sort_by(f64::total_cmp);
        let median = times[times.len() / 2];
        let p95 = times[times.len() * 95 / 100];
        eprintln!(
            "{}x{}: median {median:.1} ms, p95 {p95:.1} ms over {} frames",
            size.width,
            size.height,
            times.len()
        );
        assert!(!times.is_empty());
    }
}

#[test]
fn the_label_keeps_its_focus_as_the_arrows_bring_in_the_next_section() {
    let (_root, mut app) = sectioned();
    select(&mut app, "a-5");
    let mut window = crate::more_menu::tests::Window::new(&mut app);
    window.focus(&app, SECTION_ID);
    window.press(&mut app, Named::ArrowRight);
    assert_eq!(middle(&app), "b-0");
    assert_eq!(window.focused(&app), [iced::widget::Id::new(SECTION_ID)]);
    // Enter collapses the section it names now.
    window.press(&mut app, Named::Enter);
    assert!(app.collapsed.contains(&tag("b")));
    assert!(!app.collapsed.contains(&tag("a")));
}

/// A game the genre filter held goes when another takes the middle: what's
/// drawn goes on from where it was, rather than jump by the stop that went.
#[test]
fn a_held_game_leaves_without_the_strip_jumping() {
    use wineo_core::details::Genre;
    for (key, selected_now, target, drawn) in [
        (Named::ArrowRight, "game-06", 5, 4.0),
        (Named::ArrowLeft, "game-04", 4, 5.0),
    ] {
        let (_root, mut app, mut clock) = moving(12, 5);
        let _ = app.update(Message::Filter(crate::filter_control::Event::ToggleGenre(
            None,
        )));
        let _ = app.update(Message::OpenCard("game-05".into()));
        let mut cards = app.cards.clone();
        cards[5].genres = vec![Genre::Rpg];
        app.merge(cards);
        let _ = app.update(Message::ClosePanel);
        assert_eq!(
            (middle(&app).as_str(), app.strip.position()),
            ("game-05", 5.0)
        );
        press(&mut app, key);
        assert_eq!(selected(&app), selected_now);
        assert_eq!(middle(&app), selected_now);
        assert_eq!(app.grid_places().strip.len(), 11);
        assert_eq!((app.strip.target(), app.strip.position()), (target, drawn));
        assert!(!app.strip.settled());
        frame(&mut app, &mut clock, 16);
        let at = app.strip.position();
        assert!(at > 4.0 && at < 5.0, "{at}");
        frame(&mut app, &mut clock, 1000);
        assert_eq!(app.strip.position(), target as f32);
    }
}

/// The same when the held game also had a collapsed section to itself before
/// its open copy, so two stops go.
#[test]
fn a_held_games_own_collapsed_section_leaves_without_the_strip_jumping() {
    use wineo_core::details::Genre;
    let (_root, mut app) = boot();
    app.group = wineo_core::library::GroupBy::Tag;
    let games = [("m-0", "b"), ("m-1", "a b"), ("m-2", "b"), ("m-3", "b")];
    let cards = games.map(|(name, tags)| {
        let mut card = card(name, State::Inactive, 0);
        card.tags = tags.split(' ').map(str::to_owned).collect();
        card
    });
    let _ = app.update(Message::Loaded(Ok(cards.to_vec())));
    in_coverflow(&mut app);
    select(&mut app, "m-3");
    collapse(&mut app, "a");
    let _ = app.update(Message::Filter(crate::filter_control::Event::ToggleGenre(
        None,
    )));
    let mut clock = crate::clock::Fake::start();
    let _ = app.update(Message::OpenCard("m-1".into()));
    let mut cards = app.cards.clone();
    cards[1].genres = vec![Genre::Rpg];
    app.merge(cards);
    let _ = app.update(Message::ClosePanel);
    app.strip.snap();
    app.motion.system_reduced = false;
    // [a], m-0, m-1, m-2, m-3, and then just the last one's three.
    assert_eq!((middle(&app).as_str(), app.strip.target()), ("m-1", 2));
    press(&mut app, Named::ArrowRight);
    assert_eq!(app.grid_places().strip.len(), 3);
    assert_eq!((selected(&app), middle(&app).as_str()), ("m-2", "m-2"));
    assert_eq!((app.strip.target(), app.strip.position()), (1, 0.0));
    assert!(!app.strip.settled());
    frame(&mut app, &mut clock, 16);
    let at = app.strip.position();
    assert!(at > 0.0 && at < 1.0, "{at}");
    frame(&mut app, &mut clock, 1000);
    assert_eq!(app.strip.position(), 1.0);
}
