use jiff::SignedDuration;

use super::*;

const GAP: Duration = Duration::from_secs(2);

fn now() -> Timestamp {
    "2027-01-15T12:00:00Z".parse().unwrap()
}

fn ended(offset: SignedDuration) -> State {
    State {
        last_end: Some(now() + offset),
        ..State::default()
    }
}

#[test]
fn the_gap_runs_from_the_last_end() {
    assert_eq!(State::default().gap_left(GAP, now()), Duration::ZERO);
    for (ago, left) in [(0, 2000), (500, 1500), (1999, 1), (2000, 0), (9000, 0)] {
        assert_eq!(
            ended(SignedDuration::from_millis(-ago)).gap_left(GAP, now()),
            Duration::from_millis(left),
            "{ago}"
        );
    }
}

#[test]
fn a_clock_moved_either_way_never_costs_more_than_the_gap() {
    // Set back, so the last end is ahead.
    for ahead in [
        SignedDuration::from_millis(1),
        SignedDuration::from_hours(9000),
    ] {
        assert_eq!(ended(ahead).gap_left(GAP, now()), GAP);
    }
    // Set forward.
    assert_eq!(
        ended(SignedDuration::from_hours(-9000)).gap_left(GAP, now()),
        Duration::ZERO
    );
}

#[test]
fn a_request_still_marked_as_out_costs_the_whole_gap() {
    let state = State {
        sending: true,
        ..ended(SignedDuration::from_hours(-1))
    };
    assert_eq!(state.gap_left(GAP, now()), GAP);
}

fn paused(slowed: Option<SignedDuration>, unreachable: Option<SignedDuration>) -> State {
    let steam = |wait: Option<SignedDuration>| {
        wait.map(|wait| ("steam".to_owned(), now() + wait))
            .into_iter()
            .collect()
    };
    State {
        paused_until: steam(slowed),
        unreachable_until: steam(unreachable),
        ..State::default()
    }
}

#[test]
fn a_pause_ends_by_itself_and_one_too_long_to_be_real_is_over() {
    let hours = SignedDuration::from_hours;
    let minutes = SignedDuration::from_mins;
    let second = SignedDuration::from_secs(1);
    for (slowed, unreachable, left) in [
        (None, None, None),
        (Some(hours(1)), None, Some(hours(1))),
        (Some(hours(24)), None, Some(hours(24))),
        (Some(hours(24) + second), None, None),
        (Some(hours(0)), None, None),
        (Some(-second), None, None),
        (None, Some(minutes(10)), Some(minutes(10))),
        (None, Some(minutes(10) + second), None),
        // The later of the two, and an unreal one doesn't hide the other.
        (Some(hours(1)), Some(minutes(10)), Some(hours(1))),
        (Some(minutes(1)), Some(minutes(10)), Some(minutes(10))),
        (Some(hours(48)), Some(minutes(10)), Some(minutes(10))),
        (Some(hours(1)), Some(hours(2)), Some(hours(1))),
    ] {
        assert_eq!(
            paused(slowed, unreachable).paused_until(Source::Steam, now()),
            left.map(|left| now() + left),
            "{slowed:?} {unreachable:?}"
        );
    }
    let steam = paused(Some(hours(1)), Some(minutes(10)));
    assert_eq!(steam.paused_until(Source::GamesDb, now()), None);
}

#[test]
fn a_source_from_a_newer_wineo_keeps_its_pause() {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    let turns = Turns::new(&paths, Duration::ZERO);
    let until = Timestamp::now() + SignedDuration::from_hours(1);
    files::write_atomic(
        &turns.state,
        format!("{{\"paused_until\":{{\"newer\":\"{until}\"}},\"new\":1}}"),
    )
    .unwrap();
    let start = turns
        .take(Source::Steam, &mut || true, &mut |_| {}, &Token::new())
        .unwrap();
    let Start::Go(turn) = start else {
        panic!("no turn");
    };
    turn.end(Timestamp::now(), None);
    assert_eq!(
        turns.read().unwrap().paused_until.get("newer"),
        Some(&until)
    );
}

#[test]
fn a_clock_set_back_doesnt_stretch_the_wait_for_a_connection() {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    let turns = Turns::new(&paths, Duration::ZERO);
    let start = turns
        .take(Source::Steam, &mut || true, &mut |_| {}, &Token::new())
        .unwrap();
    let Start::Go(turn) = start else {
        panic!("no turn");
    };
    let now = Timestamp::now();
    let until = again::no_connection_until(now);
    turn.end(now, Some(Pause::NoConnection(Source::Steam, until)));
    let state = turns.read().unwrap();
    assert_eq!(state.paused_until(Source::Steam, now), Some(until));
    let back = now - SignedDuration::from_hours(3);
    assert_eq!(state.paused_until(Source::Steam, back), None);
}

#[test]
fn a_pause_made_unreal_by_the_clock_stays_gone_when_its_set_forward_again() {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    let turns = Turns::new(&paths, Duration::ZERO);
    // Saved while the clock was two days ahead of now.
    let back = Timestamp::now();
    let forward = back + SignedDuration::from_hours(48);
    let saved = State {
        paused_until: [("steam".to_owned(), forward + SignedDuration::from_hours(1))].into(),
        unreachable_until: [("github".to_owned(), forward + SignedDuration::from_mins(5))].into(),
        ..State::default()
    };
    files::write_atomic(&turns.state, encode(&saved)).unwrap();
    for source in [Source::Steam, Source::GitHub] {
        assert!(saved.paused_until(source, forward).is_some());
    }
    // Set back, so neither counts and a request goes out.
    let start = turns
        .take(Source::Steam, &mut || true, &mut |_| {}, &Token::new())
        .unwrap();
    let Start::Go(turn) = start else {
        panic!("no turn");
    };
    turn.end(Timestamp::now(), None);
    // And forward again.
    let state = turns.read().unwrap();
    for source in [Source::Steam, Source::GitHub] {
        assert_eq!(state.paused_until(source, forward), None);
    }
}
