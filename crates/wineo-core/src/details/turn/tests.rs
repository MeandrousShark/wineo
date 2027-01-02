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

fn failing(in_a_row: u32, wait: SignedDuration) -> State {
    let failing = Failing {
        in_a_row,
        until: Some(now() + wait),
    };
    State {
        failing: [("steam".to_owned(), failing)].into(),
        ..State::default()
    }
}

#[test]
fn a_third_failure_in_a_row_makes_only_its_source_wait_and_longer_each_time() {
    let mut state = State::default();
    let wait = |state: &State, source| {
        let until = state.paused_until(source, now())?;
        Some(until.duration_since(now()).as_hours())
    };
    let steam = |state: &State| wait(state, Source::Steam);
    for expected in [
        None,
        None,
        Some(1),
        Some(2),
        Some(4),
        Some(8),
        Some(16),
        Some(24),
        Some(24),
    ] {
        state.record(Source::Steam, false, now());
        assert_eq!(steam(&state), expected);
        assert_eq!(wait(&state, Source::GamesDb), None);
    }
    state.record(Source::GamesDb, true, now());
    assert_eq!(steam(&state), Some(24));
    state.record(Source::Steam, true, now());
    assert_eq!(state, State::default());
}

#[test]
fn a_wait_after_failures_that_is_too_long_to_be_real_is_over_and_forgotten() {
    let hour = SignedDuration::from_hours(1);
    let second = SignedDuration::from_secs(1);
    for (in_a_row, wait, is_real) in [
        (3, hour, true),
        (3, hour + second, false),
        (4, hour * 2, true),
        (4, hour * 2 + second, false),
        (99, hour * 24, true),
        (99, hour * 24 + second, false),
    ] {
        let mut state = failing(in_a_row, wait);
        assert_eq!(
            state.paused_until(Source::Steam, now()).is_some(),
            is_real,
            "{in_a_row} {wait:?}"
        );
        state.drop_unreal_pauses(now());
        let kept = &state.failing["steam"];
        // How many there were is still true.
        assert_eq!((kept.in_a_row, kept.until.is_some()), (in_a_row, is_real));
    }
}

fn turns_at(root: &tempfile::TempDir, gap: Duration) -> Turns {
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    Turns::new(&paths, gap)
}

/// Takes a turn for Steam, running `between` each time it waits for the gap.
fn take(turns: &Turns, between: &mut dyn FnMut()) -> Start {
    let mut waiting = |wait| {
        if wait == Wait::Gap {
            between();
        }
    };
    turns
        .take(Source::Steam, &mut || true, &mut waiting, &Token::new())
        .unwrap()
}

fn is_free(turns: &Turns) -> bool {
    let canceled = Token::new();
    canceled.cancel();
    turns.hold(&|| {}, &canceled).unwrap().is_some()
}

/// Another asker's request, gone out and over as soon as it can.
fn other_request(turns: &Turns, pause: Option<Pause>) {
    assert!(is_free(turns), "it would wait for good");
    let at_once = Turns {
        lock: turns.lock.clone(),
        state: turns.state.clone(),
        gap: Duration::ZERO,
    };
    let start = take(&at_once, &mut || panic!("there's no gap"));
    let Start::Go(turn) = start else {
        panic!("no turn");
    };
    turn.end(Timestamp::now(), pause);
}

#[test]
fn a_wait_for_the_gap_leaves_the_lock_to_others() {
    let root = tempfile::tempdir().unwrap();
    let turns = turns_at(&root, Duration::from_millis(100));
    other_request(&turns, None);
    let mut waits = 0;
    let start = take(&turns, &mut || {
        waits += 1;
        assert!(is_free(&turns));
    });
    assert!(matches!(start, Start::Go(_)));
    // The clock may be a hair slower than the sleep.
    assert!((1..=2).contains(&waits), "{waits}");
    assert!(!is_free(&turns));
}

#[test]
fn a_request_sent_during_the_wait_has_a_gap_after_it_too() {
    let root = tempfile::tempdir().unwrap();
    let gap = Duration::from_millis(300);
    let turns = turns_at(&root, gap);
    other_request(&turns, None);
    std::thread::sleep(gap / 2);
    let mut others = Vec::new();
    let start = take(&turns, &mut || {
        if others.len() < 2 {
            other_request(&turns, None);
            others.push(Timestamp::now());
        }
    });
    let since = Timestamp::now().duration_since(others[1]);
    assert!(matches!(start, Start::Go(_)));
    // Less what the other took to come back with the time.
    assert!(since >= SignedDuration::from_millis(280), "{since}");
}

#[test]
fn a_pause_set_during_the_wait_counts() {
    let root = tempfile::tempdir().unwrap();
    let turns = turns_at(&root, Duration::from_millis(50));
    other_request(&turns, None);
    let until = Timestamp::now() + SignedDuration::from_hours(1);
    let start = take(&turns, &mut || {
        other_request(&turns, Some(Pause::SlowDown(Source::Steam, until)));
    });
    assert!(matches!(start, Start::Paused(at) if at == until));
}

#[test]
fn an_end_that_isnt_known_costs_one_gap() {
    let hour = SignedDuration::from_hours(1);
    let now = Timestamp::now();
    for (sending, last_end) in [
        (true, None),
        (true, Some(now - hour)),
        (false, Some(now + hour)),
    ] {
        let root = tempfile::tempdir().unwrap();
        let gap = Duration::from_millis(100);
        let turns = turns_at(&root, gap);
        let state = State {
            sending,
            last_end,
            ..State::default()
        };
        files::write_atomic(&turns.state, encode(&state)).unwrap();
        let mut waits = 0;
        let began = Instant::now();
        let start = take(&turns, &mut || {
            waits += 1;
            assert!(waits < 5, "it never ends");
        });
        assert!(matches!(start, Start::Go(_)));
        assert!(began.elapsed() >= gap);
        // The clock may be a hair slower than the sleep.
        assert!(waits <= 2, "{waits}");
    }
}
