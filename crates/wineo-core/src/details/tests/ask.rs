//! Looking games up through the stand-in server.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use reqwest::Url;
use serde_json::{Value, json};

use super::super::saved::{self, Said, Saved};
use super::*;

const EN: Language = Language::English;

/// The games one request asks for.
fn asked(target: &str) -> Vec<u32> {
    let url = Url::parse(&format!("http://x{target}")).unwrap();
    let (_, input) = url.query_pairs().next().unwrap();
    let input: Value = serde_json::from_str(&input).unwrap();
    let ids = input["ids"].as_array().unwrap();
    ids.iter()
        .map(|id| u32::try_from(id["appid"].as_u64().unwrap()).unwrap())
        .collect()
}

fn requests(server: &Server) -> Vec<Vec<u32>> {
    let seen = server.seen();
    seen.iter().map(|seen| asked(&seen.target)).collect()
}

fn found(id: u32) -> Value {
    json!({"id": id, "success": 1, "tagids": [19]})
}

fn items(items: &[Value]) -> Reply {
    let body = json!({"response": {"store_items": items}}).to_string();
    ok(body.as_bytes())
}

fn all_found(ids: &[u32]) -> Reply {
    items(&ids.iter().copied().map(found).collect::<Vec<_>>())
}

fn broken() -> Reply {
    Reply::new(500, &[], b"")
}

/// A server that finds every game, but fails any request with one of `bad`.
fn failing_on(bad: &'static [u32]) -> Server {
    Server::start(move |target, _| {
        let ids = asked(target);
        if ids.iter().any(|id| bad.contains(id)) {
            broken()
        } else {
            all_found(&ids)
        }
    })
}

/// What was reported: found, unknown, or why it failed.
type Reports = Vec<(String, String)>;

fn word(report: &Report) -> (String, String) {
    let word = match &report.answered {
        Answered::Found => "found".to_owned(),
        Answered::Unknown => "unknown".to_owned(),
        Answered::Failed(reason) => reason.to_string(),
    };
    (report.id.as_str().to_owned(), word)
}

fn steam(online: &Online, ids: &[u32], wanted: &mut dyn FnMut(&StoreId) -> bool) -> (End, Reports) {
    let mut reports = Vec::new();
    let end = online
        .ask_steam(
            ids,
            EN,
            wanted,
            &mut |_| {},
            &mut |report| reports.push(word(&report)),
            &Token::new(),
        )
        .unwrap();
    (end, reports)
}

fn steam_all(online: &Online, ids: &[u32]) -> (End, Reports) {
    steam(online, ids, &mut |_| true)
}

impl Fixture {
    fn saved(&self, id: u32) -> Option<Saved> {
        load(&self.paths, &StoreId::steam(id), EN)
    }

    fn has_copy(&self, id: u32) -> bool {
        self.saved(id).is_some_and(|saved| saved.copy.is_some())
    }

    fn failures(&self, id: u32) -> Option<u32> {
        self.saved(id).map(|saved| saved.failures)
    }

    fn fail(&self, id: u32) {
        let said = Said::Failed(Text::plain("before"));
        saved::keep(&self.paths, &StoreId::steam(id), EN, said, Timestamp::now());
    }

    /// As if the pause for failures were over.
    fn end_failing_pause(&self) {
        let mut state: Value = serde_json::from_str(&self.state()).unwrap();
        state["failing"]["steam"]["until"] = json!("2020-01-01T00:00:00Z");
        self.write_state(&state.to_string());
    }
}

fn hours_until(end: End) -> i64 {
    let End::Paused { until } = end else {
        panic!("{end:?}");
    };
    until
        .duration_since(Timestamp::now())
        .as_secs_f64()
        .div_euclid(3500.0) as i64
}

#[test]
fn zero_is_never_asked_for() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    let online = f.online(&server.base);
    assert_eq!(steam_all(&online, &[0]), (End::Done, Vec::new()));
    assert_eq!(server.count(), 0);
    let (end, reports) = steam_all(&online, &[0, 5, 0]);
    assert_eq!(end, End::Done);
    assert_eq!(reports, [("5".to_owned(), "found".to_owned())]);
    assert_eq!(requests(&server), [[5]]);
    assert_eq!(f.saved(0), None);
}

#[test]
fn steam_is_asked_for_fifty_at_a_time_in_order_and_each_once() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    let ids: Vec<u32> = (1..=120).rev().collect();
    let twice = [ids.clone(), ids.clone()].concat();
    let (end, reports) = steam_all(&f.online(&server.base), &twice);
    assert_eq!(end, End::Done);
    let expected: Vec<Vec<u32>> = ids.chunks(50).map(<[u32]>::to_vec).collect();
    assert_eq!(requests(&server), expected);
    let reported: Vec<String> = reports.iter().map(|report| report.0.clone()).collect();
    assert_eq!(reported, ids.iter().map(u32::to_string).collect::<Vec<_>>());
    assert!(ids.iter().all(|id| f.has_copy(*id)));
    assert!(
        server.seen()[0]
            .target
            .starts_with("/api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json=")
    );
}

#[test]
fn each_game_in_a_request_has_its_own_row() {
    let f = Fixture::new();
    let server = Server::start(|_, _| {
        items(&[
            json!({"id": 1, "success": 15, "appid": 0}),
            json!({"id": 3, "success": 1, "tagids": {}}),
            json!({"id": 4, "success": 8}),
            found(5),
            found(99),
        ])
    });
    let (end, reports) = steam_all(&f.online(&server.base), &[1, 2, 3, 4, 5]);
    assert_eq!(end, End::Done);
    let words: Vec<&str> = reports.iter().map(|report| report.1.as_str()).collect();
    assert_eq!(
        words,
        [
            "unknown",
            "the server's answer leaves this game out",
            "the server's answer isn't in the form wineo expects",
            "the server answered with result 8 for this game",
            "found",
        ]
    );
    assert_eq!(server.count(), 1);
    let failures: Vec<Option<u32>> = (1..=5).map(|id| f.failures(id)).collect();
    assert_eq!(failures, [Some(0), Some(1), Some(1), Some(1), Some(0)]);
    assert!(f.has_copy(5) && !f.has_copy(1) && f.saved(99).is_none());
    // Failed among others, so none of them counts against Steam.
    assert!(!f.state().contains("in_a_row"));
}

/// Two that each make a request fail, and wineo closed on the way.
#[test]
fn two_bad_games_cost_the_other_48_nothing_across_a_restart() {
    let f = Fixture::new();
    let server = failing_on(&[7, 33]);
    let ids: Vec<u32> = (1..=50).collect();
    let token = Token::new();
    let mut reported = 0;
    let end = f
        .online(&server.base)
        .ask_steam(
            &ids,
            EN,
            &mut |_| true,
            &mut |_| {},
            &mut |_| {
                reported += 1;
                if reported == 10 {
                    token.cancel();
                }
            },
            &token,
        )
        .unwrap();
    assert_eq!(end, End::Canceled);
    assert_eq!(f.failures(7), Some(1));
    assert_eq!(f.saved(11), None);

    let before = server.count();
    let now = Timestamp::now();
    let mut due = |id: &StoreId| load(&f.paths, id, EN).is_none_or(|saved| saved.is_due(now));
    let (end, _) = steam(&f.online(&server.base), &ids, &mut due);
    assert_eq!(end, End::Done);
    for id in &ids {
        assert_eq!(f.has_copy(*id), ![7, 33].contains(id), "{id}");
    }
    assert_eq!((f.failures(7), f.failures(33)), (Some(1), Some(1)));
    let after = requests(&server).split_off(before);
    // Smaller than before, and without the one that failed.
    assert_eq!(after[0], (11..=50).collect::<Vec<u32>>());
    assert!(after[1..].iter().all(|group| group.len() == 1));
    assert_eq!(after.len(), 41);
}

#[test]
fn a_game_that_failed_is_asked_for_alone_after_the_rest() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    f.fail(2);
    f.fail(3);
    let online = f.online(&server.base);
    steam_all(&online, &[2, 1, 3, 4]);
    assert_eq!(requests(&server), [vec![1, 4], vec![2], vec![3]]);
    // An answer puts it with the others again.
    steam_all(&online, &[1, 2, 3, 4]);
    assert_eq!(requests(&server)[3], [1, 2, 3, 4]);
}

#[test]
fn a_group_that_failed_is_gone_through_before_the_games_that_failed_earlier() {
    let f = Fixture::new();
    let server = failing_on(&[2]);
    f.fail(9);
    steam_all(&f.online(&server.base), &[9, 1, 2]);
    assert_eq!(requests(&server), [vec![1, 2], vec![1], vec![2], vec![9]]);
}

#[test]
fn a_game_that_fails_in_an_answer_for_several_doesnt_count_against_steam() {
    let f = Fixture::new();
    let server = Server::start(|_, _| items(&[json!({"id": 1, "success": 8}), found(2)]));
    steam_all(&f.online(&server.base), &[1, 2]);
    assert_eq!(f.failures(1), Some(1));
    assert!(!f.state().contains("in_a_row"));
}

/// Two failures alone, so the next one would make Steam wait.
fn after_two_failures(
    reply: impl Fn(&[u32]) -> Reply + Send + Sync + 'static,
) -> (Fixture, Server) {
    let f = Fixture::new();
    let server = Server::start(move |target, _| {
        let ids = asked(target);
        if ids[0] >= 100 { broken() } else { reply(&ids) }
    });
    for id in [100, 101] {
        steam_all(&f.online(&server.base), &[id]);
    }
    assert!(f.state().contains("\"in_a_row\":2"));
    (f, server)
}

#[test]
fn an_answer_with_no_games_answer_is_a_failed_request() {
    let answers: [fn(u32) -> Value; 3] = [
        |_| json!(null),
        |id| found(id + 50),
        |id| json!({"id": id, "success": 2}),
    ];
    for answer in answers {
        let (f, server) = after_two_failures(move |ids| {
            items(&ids.iter().copied().map(answer).collect::<Vec<_>>())
        });
        let (end, reports) = steam_all(&f.online(&server.base), &[1, 2, 3]);
        // The group blames nobody and changes no count. The first one alone
        // is the third failure in a row.
        assert_eq!(hours_until(end), 1);
        assert_eq!(requests(&server)[2..], [vec![1, 2, 3], vec![1]]);
        assert_eq!(reports.len(), 1);
        assert_eq!((f.failures(1), f.failures(2)), (Some(1), None));
        assert!(f.state().contains("\"in_a_row\":3"));
    }
}

#[test]
fn one_answered_game_ends_the_row_and_the_rest_have_failed() {
    for answered in [found(2), json!({"id": 2, "success": 15})] {
        let (f, server) =
            after_two_failures(move |_| items(&[json!({"id": 1, "success": 8}), answered.clone()]));
        let (end, reports) = steam_all(&f.online(&server.base), &[1, 2, 3]);
        assert_eq!((end, reports.len()), (End::Done, 3));
        assert_eq!(server.count(), 3);
        assert_eq!((f.failures(1), f.failures(3)), (Some(1), Some(1)));
        assert!(!f.state().contains("in_a_row"));
    }
}

#[test]
fn a_game_that_fails_while_its_group_waits_leaves_the_group() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    let mut first = true;
    let (end, reports) = steam(&f.online(&server.base), &[1, 2, 3], &mut |_| {
        // Another wineo's request ended just before this one's turn.
        if std::mem::take(&mut first) {
            f.fail(2);
        }
        true
    });
    assert_eq!(end, End::Done);
    assert_eq!(requests(&server), [vec![1, 3], vec![2]]);
    assert_eq!(reports.len(), 3);
}

/// `Online` allowed for the first `times` looks, and what the state file
/// held at each look.
fn allowed_for(f: &Fixture, server: &Server, times: usize) -> (Online, Arc<Mutex<Vec<String>>>) {
    let states = Arc::new(Mutex::new(Vec::new()));
    let (all, path) = (states.clone(), f.paths.details_turns());
    let online = f.online(&server.base).only_while(move || {
        let mut all = all.lock().unwrap();
        all.push(fs::read_to_string(&path).unwrap_or_default());
        all.len() <= times
    });
    (online, states)
}

#[test]
fn whether_it_may_is_the_last_thing_looked_at_before_a_request() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    let (online, states) = allowed_for(&f, &server, 0);
    let (end, reports) = steam(&online, &[1, 2], &mut |_| true);
    assert_eq!((end, reports.len()), (End::Canceled, 0));
    let id = StoreId::new(Store::Gog, "1").unwrap();
    let end = online
        .ask_gamesdb(&id, &mut |_| true, &mut |_| {}, &mut |_| {}, &Token::new())
        .unwrap();
    assert_eq!(end, End::Canceled);
    assert_eq!(server.count(), 0);
    let states = states.lock().unwrap();
    assert_eq!(states.len(), 2);
    for state in &*states {
        assert!(state.contains("\"sending\":true"), "{state}");
    }
    // Nothing went out, and the file says so.
    assert!(f.state().contains("\"sending\":false"), "{}", f.state());
    assert!(f.state().contains("\"last_end\":null"), "{}", f.state());
}

#[test]
fn a_no_while_an_answer_is_saved_drops_the_rest_of_it() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    // One look before the request, then one for each game.
    let (online, _) = allowed_for(&f, &server, 2);
    let (end, reports) = steam(&online, &[1, 2, 3], &mut |_| true);
    assert_eq!((end, reports.len()), (End::Canceled, 1));
    assert_eq!([1, 2, 3].map(|id| f.has_copy(id)), [true, false, false]);
    assert_eq!(server.count(), 1);

    let f = Fixture::new();
    let (online, _) = allowed_for(&f, &server, 1);
    let id = StoreId::new(Store::Gog, "1").unwrap();
    let mut reports = 0;
    let end = online
        .ask_gamesdb(
            &id,
            &mut |_| true,
            &mut |_| {},
            &mut |_| reports += 1,
            &Token::new(),
        )
        .unwrap();
    assert_eq!((end, reports), (End::Canceled, 0));
    assert_eq!(load(&f.paths, &id, EN), None);
    assert_eq!(server.count(), 2);
}

#[test]
fn games_no_longer_wanted_are_left_out() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    let online = f.online(&server.base);
    let mut wanted = |id: &StoreId| !["1", "3"].contains(&id.as_str());
    let (end, reports) = steam(&online, &[1, 2, 3, 4], &mut wanted);
    assert_eq!(end, End::Done);
    assert_eq!(requests(&server), [[2, 4]]);
    let found = |id: &str| (id.to_owned(), "found".to_owned());
    assert_eq!(reports, [found("2"), found("4")]);
    let (end, reports) = steam(&online, &[5, 6], &mut |_| false);
    assert_eq!((end, reports.len(), server.count()), (End::Done, 0, 1));
}

/// Results are saved before the next request can go out, so whoever is next
/// sees them.
#[test]
fn nothing_is_asked_for_twice_by_several_at_once() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    let ids: Vec<u32> = (1..=60).collect();
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let online = f.online(&server.base);
                for id in &ids {
                    let mut missing = |id: &StoreId| load(&f.paths, id, EN).is_none();
                    steam(&online, &[*id], &mut missing);
                }
            });
        }
    });
    let mut counts = BTreeMap::new();
    for id in requests(&server).concat() {
        *counts.entry(id).or_insert(0) += 1;
    }
    assert_eq!(counts.len(), 60);
    assert!(counts.values().all(|count| *count == 1), "{counts:?}");
}

#[test]
fn three_failures_alone_in_a_row_make_steam_wait() {
    let f = Fixture::new();
    let server = Server::start(|target, _| {
        if target.starts_with("/api.steampowered.com/") {
            broken()
        } else {
            Reply::new(404, &[], b"")
        }
    });
    let online = f.online(&server.base);
    let (end, reports) = steam_all(&online, &[1, 2, 3, 4, 5]);
    assert_eq!(hours_until(end), 1);
    assert_eq!(
        requests(&server),
        [vec![1, 2, 3, 4, 5], vec![1], vec![2], vec![3]]
    );
    assert_eq!(reports.len(), 3);
    assert_eq!(f.failures(3), Some(1));
    // Not blamed, since nothing was asked about them alone.
    assert_eq!((f.saved(4), f.saved(5)), (None, None));
    let gog = StoreId::new(Store::Gog, "7").unwrap();
    assert_eq!(gamesdb(&online, &gog).0, End::Done);
}

#[test]
fn a_row_of_failures_goes_on_after_a_restart_and_each_wait_is_longer() {
    let f = Fixture::new();
    let server = failing_on(&[1, 2, 3, 4, 5]);
    for id in [1, 2, 3] {
        // A new one each time, as after a restart.
        assert_eq!(steam_all(&f.online(&server.base), &[id]).0, End::Done);
    }
    let online = f.online(&server.base);
    assert_eq!(hours_until(steam_all(&online, &[9]).0), 1);
    f.end_failing_pause();
    assert_eq!(hours_until(steam_all(&online, &[4, 5]).0), 2);
    // One more was enough, and the next wasn't asked for.
    assert_eq!((f.failures(4), f.failures(5)), (Some(1), None));
    f.end_failing_pause();
    // Steam answers, so the next failure is the first of a new row.
    assert_eq!(steam_all(&online, &[9, 1]).0, End::Done);
    assert_eq!(steam_all(&online, &[2]).0, End::Done);
    assert_eq!(steam_all(&online, &[8]).0, End::Done);
}

#[test]
fn an_answer_between_failures_keeps_steam_going() {
    let f = Fixture::new();
    let server = failing_on(&[1, 2, 3, 4]);
    let online = f.online(&server.base);
    for id in [1, 2, 8, 3, 4] {
        assert_eq!(steam_all(&online, &[id]).0, End::Done, "{id}");
    }
    assert_eq!(steam_all(&online, &[3]).0, End::Done);
    assert_eq!(hours_until(steam_all(&online, &[9]).0), 1);
}

#[test]
fn an_empty_answer_blames_a_game_only_when_its_alone() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"{\"response\":{}}"));
    let (end, reports) = steam_all(&f.online(&server.base), &[1, 2]);
    assert_eq!(end, End::Done);
    assert_eq!(requests(&server), [vec![1, 2], vec![1], vec![2]]);
    let reason = "the server's answer isn't in the form wineo expects";
    assert!(reports.iter().all(|report| report.1 == reason));
}

/// A 404 for the whole request says nothing about the games in it.
#[test]
fn steam_not_knowing_the_address_isnt_not_knowing_the_game() {
    let f = Fixture::new();
    let server = Server::start(|_, _| Reply::new(404, &[], b""));
    let (_, reports) = steam_all(&f.online(&server.base), &[1]);
    assert_ne!(reports[0].1, "unknown");
    assert_eq!(f.failures(1), Some(1));
}

#[test]
fn a_redirect_that_isnt_followed_is_a_failure_like_any_other() {
    let f = Fixture::new();
    let server = Server::start(|_, _| Reply::new(302, &[("Location", "http://localhost:1/")], b""));
    let (_, reports) = steam_all(&f.online(&server.base), &[1]);
    assert_eq!(reports[0].1, "the server redirected to another server");
    assert_eq!(f.failures(1), Some(1));
    assert!(f.state().contains("\"in_a_row\":1"));
}

#[test]
fn a_source_that_has_to_wait_blames_no_game() {
    for status in [429, 403] {
        let f = Fixture::new();
        let server = Server::start(move |_, _| Reply::new(status, &[], b""));
        let online = f.online(&server.base);
        let (end, reports) = steam_all(&online, &[1, 2]);
        assert!(matches!(end, End::SlowDown { .. }), "{end:?}");
        let (again, _) = steam_all(&online, &[1]);
        assert!(matches!(again, End::Paused { .. }), "{again:?}");
        assert_eq!((reports.len(), server.count()), (0, 1));
        assert_eq!(f.saved(1), None);
        assert!(!f.state().contains("in_a_row"));
    }
    let f = Fixture::new();
    let refused = wineo_gog::fake::refused();
    let (end, _) = steam_all(&f.online(&refused), &[1]);
    assert!(matches!(end, End::NoConnection { .. }), "{end:?}");
    assert_eq!(f.saved(1), None);
}

#[test]
fn what_cant_be_saved_is_still_reported() {
    let f = Fixture::new();
    let dir = f.paths.details_dir();
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    fs::write(dir, "in the way").unwrap();
    let server = failing_on(&[]);
    let mut reports = Vec::new();
    f.online(&server.base)
        .ask_steam(
            &[1, 2],
            EN,
            &mut |_| true,
            &mut |_| {},
            &mut |report| reports.push(report),
            &Token::new(),
        )
        .unwrap();
    assert_eq!(reports.len(), 2);
    for report in reports {
        assert!(report.saved.copy.is_some() && report.unsaved.is_some());
    }
}

/// The folder can go while a request is out.
#[test]
fn a_cache_folder_deleted_during_a_request_is_made_again() {
    let f = Fixture::new();
    let dir = f.paths.details_dir();
    fs::create_dir_all(&dir).unwrap();
    let cache = dir.parent().unwrap().to_owned();
    let server = Server::start(move |target, _| {
        fs::remove_dir_all(&cache).unwrap();
        all_found(&asked(target))
    });
    steam_all(&f.online(&server.base), &[1]);
    assert!(f.has_copy(1));
}

#[test]
fn the_wait_is_told_to_the_caller() {
    let f = Fixture::new();
    let server = failing_on(&[]);
    let online = f.online_with(&server.base, SHORT, TIME_LIMIT);
    let waits = Mutex::new(Vec::new());
    for id in [1, 2] {
        online
            .ask_steam(
                &[id],
                EN,
                &mut |_| true,
                &mut |wait| waits.lock().unwrap().push((id, wait)),
                &mut |_| {},
                &Token::new(),
            )
            .unwrap();
    }
    assert_eq!(waits.into_inner().unwrap(), [(2, Wait::Gap)]);
}

fn gamesdb(online: &Online, id: &StoreId) -> (End, Reports) {
    let mut reports = Vec::new();
    let end = online
        .ask_gamesdb(
            id,
            &mut |_| true,
            &mut |_| {},
            &mut |report| reports.push(word(&report)),
            &Token::new(),
        )
        .unwrap();
    (end, reports)
}

#[test]
fn a_gamesdb_game_goes_from_failed_to_found_and_stays_so() {
    let f = Fixture::new();
    let good = json!({
        "platform_id": "epic", "external_id": "a/../b?c",
        "game": {"summary": {"*": "A game."}},
    });
    let empty = json!({"platform_id": "epic", "external_id": "a/../b?c", "game": {}});
    let other = json!({"platform_id": "epic", "external_id": "x", "game": {}});
    let replies = Arc::new([
        broken(),
        ok(other.to_string().as_bytes()),
        Reply::new(404, &[], b""),
        ok(good.to_string().as_bytes()),
        Reply::new(404, &[], b""),
        ok(empty.to_string().as_bytes()),
        Reply::new(403, &[], b""),
    ]);
    let server = Server::start(move |_, before| replies[before].clone());
    let online = f.online(&server.base);
    let id = StoreId::new(Store::Epic, "a/../b?c").unwrap();
    for (word, failures, has_copy) in [
        ("the server answered 500 Internal Server Error", 1, false),
        (
            "the server's answer isn't in the form wineo expects",
            2,
            false,
        ),
        ("unknown", 0, false),
        ("found", 0, true),
        ("unknown", 0, true),
        ("unknown", 0, true),
        ("the server answered 403 Forbidden", 1, true),
    ] {
        let (end, reports) = gamesdb(&online, &id);
        assert_eq!(end, End::Done);
        assert_eq!(reports, [("a/../b?c".to_owned(), word.to_owned())]);
        let saved = load(&f.paths, &id, EN).unwrap();
        assert_eq!((saved.failures, saved.copy.is_some()), (failures, has_copy));
    }
    // Encoded, so it's still one part of the path.
    assert_eq!(
        server.seen()[0].target,
        "/gamesdb.gog.com/platforms/epic/external_releases/a%2F..%2Fb%3Fc"
    );
}

#[test]
fn gamesdb_failures_never_make_it_wait() {
    let f = Fixture::new();
    let server = Server::start(|_, _| broken());
    let online = f.online(&server.base);
    for id in 1..=4 {
        let id = StoreId::new(Store::Gog, &id.to_string()).unwrap();
        assert_eq!(gamesdb(&online, &id).0, End::Done);
    }
    assert_eq!(server.count(), 4);
}
