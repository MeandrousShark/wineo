use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

use jiff::SignedDuration;
use tempfile::TempDir;

use super::*;
use crate::test_script::KillOnDrop;

mod ask;
pub(super) mod server;

use server::{Reply, Server};

const URL: &str = "https://store.example/games/1?l=english";
/// Short enough to wait for, long enough to measure.
const SHORT: Duration = Duration::from_millis(150);

struct Fixture {
    root: TempDir,
    paths: Paths,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_at(root.path());
        Self { root, paths }
    }

    fn online(&self, base: &str) -> Online {
        self.online_with(base, Duration::ZERO, TIME_LIMIT)
    }

    fn online_with(&self, base: &str, gap: Duration, time_limit: Duration) -> Online {
        let address = Address::select(true, Some(base)).unwrap();
        Online::at(&self.paths, address, gap, time_limit).unwrap()
    }

    fn state(&self) -> String {
        fs::read_to_string(self.paths.details_turns()).unwrap()
    }

    fn write_state(&self, text: &str) {
        let path = self.paths.details_turns();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

fn paths_at(root: &Path) -> Paths {
    Paths::from_lookup(|key| (key == "HOME").then(|| root.into())).unwrap()
}

fn ask(online: &Online, source: Source) -> Outcome {
    ask_for(online, &Request::new(source, URL))
}

fn ask_for(online: &Online, request: &Request<'_>) -> Outcome {
    online
        .ask(request, &mut || true, &mut |_| {}, &Token::new())
        .unwrap()
}

fn body(outcome: Outcome) -> Vec<u8> {
    match outcome {
        Outcome::Answer(answer) => answer.body,
        other => panic!("{other:?}"),
    }
}

fn ok(body: &[u8]) -> Reply {
    Reply::new(200, &[], body)
}

fn says(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Failed(reason) => reason.to_string(),
        other => panic!("{other:?}"),
    }
}

/// Cancels once `ready` says so, and gives back when it did.
fn cancel_when(
    token: &Token,
    ready: impl Fn() -> bool + Send + 'static,
) -> thread::JoinHandle<Instant> {
    let token = token.clone();
    thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !ready() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        // Past the first look at the token, into the wait itself.
        thread::sleep(Duration::from_millis(100));
        token.cancel();
        Instant::now()
    })
}

#[test]
fn an_answer_comes_with_its_etag_and_an_unchanged_one_without_a_body() {
    let f = Fixture::new();
    let server = Server::start(|_, before| match before {
        0 => Reply::new(200, &[("ETag", "\"one\"")], b"hello"),
        _ => Reply::raw(b"HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".to_vec()),
    });
    let online = f.online(&server.base);
    let Outcome::Answer(answer) = ask(&online, Source::Steam) else {
        panic!("no answer");
    };
    assert_eq!(answer.body, b"hello");
    assert_eq!(answer.etag.as_deref(), Some("\"one\""));
    let request = Request {
        etag: answer.etag.as_deref(),
        ..Request::new(Source::Steam, URL)
    };
    assert_eq!(ask_for(&online, &request), Outcome::Unchanged);
    // Nothing was asked to compare, so this 304 answers nothing. A damaged
    // ETag is left out instead of stopping the request.
    let damaged = Request {
        etag: Some("a\nb"),
        ..request
    };
    for request in [Request::new(Source::Steam, URL), damaged] {
        assert_eq!(
            says(&ask_for(&online, &request)),
            "the server answered 304 Not Modified"
        );
    }
    let seen = server.seen();
    assert_eq!(seen[0].target, "/store.example/games/1?l=english");
    let conditional: Vec<bool> = seen
        .iter()
        .map(|seen| seen.head.to_lowercase().contains("if-none-match: \"one\""))
        .collect();
    assert_eq!(conditional, [false, true, false, false]);
}

#[test]
fn each_status_is_told_apart_by_source() {
    let f = Fixture::new();
    let server = Server::start(|target, _| {
        let status = target.rsplit('/').next().unwrap().parse().unwrap();
        Reply::new(status, &[], b"no")
    });
    let all = [
        Source::Steam,
        Source::GamesDb,
        Source::ProtonDb,
        Source::GitHub,
    ];
    for source in all {
        for status in [404, 403, 429, 500, 503, 401, 204] {
            // A pause from the round before would answer for the server.
            f.write_state("{}");
            let url = format!("https://store.example/{status}");
            let outcome = ask_for(&f.online(&server.base), &Request::new(source, &url));
            let slow = status == 429
                || status == 403 && matches!(source, Source::Steam | Source::ProtonDb);
            match outcome {
                Outcome::Unknown => assert_eq!(status, 404),
                Outcome::SlowDown { .. } => assert!(slow, "{source:?} {status}"),
                Outcome::Failed(reason) => {
                    assert!(!slow && status != 404, "{source:?} {status}");
                    assert!(
                        reason
                            .to_string()
                            .starts_with(&format!("the server answered {status} ")),
                        "{reason}"
                    );
                }
                other => panic!("{source:?} {status}: {other:?}"),
            }
        }
    }
}

/// Asks the server it's told of, for the tests that need another process.
#[test]
fn asking_child() {
    let Some(root) = std::env::var_os("WINEO_DETAILS_TEST_ROOT") else {
        return;
    };
    let base = std::env::var("WINEO_DETAILS_TEST_BASE").unwrap();
    let address = Address::select(true, Some(&base)).unwrap();
    let online = Online::at(&paths_at(root.as_ref()), address, SHORT, TIME_LIMIT).unwrap();
    for _ in 0..2 {
        body(ask(&online, Source::Steam));
    }
}

fn spawn_child(f: &Fixture, base: &str) -> KillOnDrop {
    KillOnDrop::new(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "details::tests::asking_child"])
            .env("WINEO_DETAILS_TEST_ROOT", f.root.path())
            .env("WINEO_DETAILS_TEST_BASE", base)
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

#[test]
fn threads_and_processes_take_turns_with_a_gap() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"x").after(Duration::from_millis(30)));
    let mut children = [spawn_child(&f, &server.base), spawn_child(&f, &server.base)];
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                // One each, as two windows would have.
                let online = f.online_with(&server.base, SHORT, TIME_LIMIT);
                for _ in 0..2 {
                    body(ask(&online, Source::GamesDb));
                }
            });
        }
    });
    for child in &mut children {
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(server.count(), 8);
    server.assert_spaced(SHORT);
}

#[test]
fn the_real_gap_is_two_seconds() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"x"));
    let address = Address::select(true, Some(&server.base)).unwrap();
    let online = Online::at(&f.paths, address, GAP, TIME_LIMIT).unwrap();
    for source in [Source::Steam, Source::GitHub] {
        body(ask(&online, source));
    }
    server.assert_spaced(Duration::from_secs(2));
}

#[test]
fn every_redirect_is_a_request_with_a_turn_and_a_check_of_its_own() {
    let f = Fixture::new();
    let server = Server::start(|_, before| match before {
        0 => Reply::new(302, &[("Location", "/store.example/b")], b""),
        1 => Reply::new(308, &[("Location", "c?d=e")], b""),
        _ => ok(b"there"),
    });
    let online = f.online_with(&server.base, SHORT, TIME_LIMIT);
    let mut checks = 0;
    let outcome = online
        .ask(
            &Request::new(Source::Steam, URL),
            &mut || {
                checks += 1;
                true
            },
            &mut |_| {},
            &Token::new(),
        )
        .unwrap();
    assert_eq!(body(outcome), b"there");
    assert_eq!(checks, 3);
    let targets: Vec<String> = server.seen().into_iter().map(|seen| seen.target).collect();
    assert_eq!(
        targets[1..],
        ["/store.example/b", "/store.example/c?d=e"],
        "{targets:?}"
    );
    server.assert_spaced(SHORT);
}

#[test]
fn a_check_that_changes_its_mind_stops_at_the_next_hop() {
    let f = Fixture::new();
    let server = Server::start(|_, _| Reply::new(302, &[("Location", "/b")], b""));
    let mut checks = 0;
    let outcome = f
        .online(&server.base)
        .ask(
            &Request::new(Source::Steam, URL),
            &mut || {
                checks += 1;
                checks == 1
            },
            &mut |_| {},
            &Token::new(),
        )
        .unwrap();
    assert_eq!(outcome, Outcome::NotNeeded);
    assert_eq!(server.count(), 1);
}

#[test]
fn redirects_stop_at_a_limit() {
    let f = Fixture::new();
    let server = Server::start(|_, _| Reply::new(302, &[("Location", "/again")], b""));
    let outcome = ask(&f.online(&server.base), Source::Steam);
    assert_eq!(says(&outcome), "the server redirected too many times");
    // The first one and five redirects.
    assert_eq!(server.count(), 6);
}

#[test]
fn a_redirect_to_another_server_is_refused() {
    let f = Fixture::new();
    let other = Server::start(|_, _| ok(b"wrong"));
    let port_of = |base: &str| base.rsplit(':').next().unwrap().to_owned();
    let port = port_of(&other.base);
    let to = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let location = to.clone();
    let server =
        Server::start(move |_, _| Reply::new(302, &[("Location", &location.lock().unwrap())], b""));
    let own = port_of(&server.base);
    for elsewhere in [
        format!("http://127.0.0.1:{port}/"),
        format!("//127.0.0.1:{port}/"),
        format!("http://localhost:{own}/"),
        format!("https://127.0.0.1:{own}/"),
    ] {
        to.lock().unwrap().clone_from(&elsewhere);
        let before = server.count();
        let outcome = ask(&f.online(&server.base), Source::Steam);
        assert_eq!(
            says(&outcome),
            "the server redirected to another server",
            "{elsewhere}"
        );
        assert_eq!(server.count(), before + 1, "{elsewhere}");
    }
    assert_eq!(other.count(), 0);
}

#[test]
fn a_trickling_answer_runs_into_the_overall_limit() {
    let f = Fixture::new();
    // Each piece comes well within the limit. All of them take 10 seconds.
    let server = Server::start(|_, _| ok(&[b'x'; 1000]).drip(10, Duration::from_millis(100)));
    let online = f.online_with(&server.base, Duration::ZERO, Duration::from_millis(500));
    let started = Instant::now();
    let outcome = ask(&online, Source::Steam);
    let took = started.elapsed();
    assert_eq!(says(&outcome), "the server took too long to answer");
    assert!(took >= Duration::from_millis(500), "{took:?}");
    assert!(took < Duration::from_secs(4), "{took:?}");
}

#[test]
fn redirects_share_one_time_limit() {
    let f = Fixture::new();
    let slow = Duration::from_millis(400);
    let server = Server::start(move |_, before| {
        match before {
            0 => Reply::new(302, &[("Location", "/b")], b""),
            _ => ok(b"late"),
        }
        .after(slow)
    });
    let online = f.online_with(&server.base, Duration::ZERO, Duration::from_millis(600));
    assert_eq!(
        says(&ask(&online, Source::Steam)),
        "the server took too long to answer"
    );
    assert_eq!(server.count(), 2);
}

#[test]
fn waiting_for_a_turn_takes_nothing_from_the_time_limit() {
    let f = Fixture::new();
    let server = Server::start(|_, before| match before {
        0 => Reply::new(302, &[("Location", "/b")], b""),
        _ => ok(b"in time"),
    });
    let online = f.online_with(
        &server.base,
        Duration::from_millis(1200),
        Duration::from_millis(1000),
    );
    assert_eq!(body(ask(&online, Source::Steam)), b"in time");
}

#[test]
fn an_answer_over_the_size_limit_is_refused() {
    let f = Fixture::new();
    let server = Server::start(|target, _| {
        let size = if target.ends_with("over") { 1001 } else { 1000 };
        let body = vec![b'x'; size];
        if target.contains("unsized") {
            Reply::raw(fake_unsized(&body))
        } else {
            ok(&body)
        }
        .drip(300, Duration::from_millis(1))
    });
    let online = f.online(&server.base);
    for (path, fits) in [
        ("sized/fits", true),
        ("sized/over", false),
        ("unsized/fits", true),
        ("unsized/over", false),
    ] {
        let url = format!("https://store.example/{path}");
        let request = Request {
            size_limit: 1000,
            ..Request::new(Source::GitHub, &url)
        };
        let outcome = ask_for(&online, &request);
        if fits {
            assert_eq!(body(outcome).len(), 1000, "{path}");
        } else {
            assert_eq!(says(&outcome), "the server's answer is too large", "{path}");
        }
    }
    assert_eq!(Request::new(Source::Steam, URL).size_limit, 1 << 20);
}

fn fake_unsized(body: &[u8]) -> Vec<u8> {
    wineo_gog::fake::unsized_response(200, &[], body)
}

#[test]
fn an_answer_that_breaks_off_has_failed() {
    let f = Fixture::new();
    let server = Server::start(|_, _| {
        Reply::raw(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nshort".to_vec())
    });
    let outcome = ask(&f.online(&server.base), Source::Steam);
    assert!(
        says(&outcome).starts_with("the connection failed: "),
        "{outcome:?}"
    );
}

#[test]
fn slow_down_pauses_its_source_and_no_other() {
    let f = Fixture::new();
    let server = Server::start(|_, before| match before {
        0 => Reply::new(429, &[("Retry-After", "7200")], b""),
        _ => ok(b"x"),
    });
    let before = Timestamp::now();
    let Outcome::SlowDown { until } = ask(&f.online(&server.base), Source::Steam) else {
        panic!("not slowed down");
    };
    let waits = until.duration_since(before);
    assert!(waits >= SignedDuration::from_hours(2), "{waits}");
    assert!(waits < SignedDuration::from_mins(125), "{waits}");
    // Another wineo reads it from the file.
    let other = f.online(&server.base);
    assert_eq!(ask(&other, Source::Steam), Outcome::Paused { until });
    assert_eq!(server.count(), 1);
    body(ask(&other, Source::ProtonDb));
    // And the pause outlives the request in between.
    assert_eq!(ask(&other, Source::Steam), Outcome::Paused { until });
    assert_eq!(server.count(), 2);
}

#[test]
fn slow_down_can_give_a_date() {
    let f = Fixture::new();
    let at = Timestamp::now() + SignedDuration::from_hours(3);
    let date = jiff::fmt::rfc2822::DateTimePrinter::new()
        .timestamp_to_rfc9110_string(&at)
        .unwrap();
    let server = Server::start(move |_, _| Reply::new(403, &[("Retry-After", &date)], b""));
    let Outcome::SlowDown { until } = ask(&f.online(&server.base), Source::ProtonDb) else {
        panic!("not slowed down");
    };
    assert_eq!(until.as_second(), at.as_second());
}

#[test]
fn no_connection_pauses_its_source_and_no_other() {
    let f = Fixture::new();
    let refused = wineo_gog::fake::refused();
    let before = Timestamp::now();
    let Outcome::NoConnection { until } = ask(&f.online(&refused), Source::GamesDb) else {
        panic!("connected");
    };
    let waits = until.duration_since(before);
    assert!(waits >= SignedDuration::from_mins(10), "{waits}");
    assert!(waits < SignedDuration::from_mins(12), "{waits}");
    let server = Server::start(|_, _| ok(b"x"));
    let online = f.online(&server.base);
    assert_eq!(ask(&online, Source::GamesDb), Outcome::Paused { until });
    assert_eq!(server.count(), 0);
    for source in [Source::Steam, Source::ProtonDb, Source::GitHub] {
        body(ask(&online, source));
    }
    // And the pause outlives the requests in between.
    assert_eq!(ask(&online, Source::GamesDb), Outcome::Paused { until });
    assert_eq!(server.count(), 3);
}

#[test]
fn a_no_sends_nothing_and_records_nothing() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"x"));
    let outcome = f
        .online(&server.base)
        .ask(
            &Request::new(Source::Steam, URL),
            &mut || false,
            &mut |_| {},
            &Token::new(),
        )
        .unwrap();
    assert_eq!(outcome, Outcome::NotNeeded);
    assert_eq!(server.count(), 0);
    assert!(!f.paths.details_turns().exists());
}

#[test]
fn the_check_runs_once_the_other_request_is_over() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"x").after(Duration::from_millis(400)));
    let online = f.online_with(&server.base, SHORT, TIME_LIMIT);
    thread::scope(|scope| {
        scope.spawn(|| body(ask(&online, Source::Steam)));
        server.wait_for(1);
        let mut waits = Vec::new();
        let outcome = online
            .ask(
                &Request::new(Source::Steam, URL),
                // Not needed once the first one's answer is in.
                &mut || server.seen()[0].over.is_none(),
                &mut |wait| waits.push(wait),
                &Token::new(),
            )
            .unwrap();
        assert_eq!(outcome, Outcome::NotNeeded);
        // Told once, though it waited for the gap as well.
        assert_eq!(waits, [Wait::Turn]);
    });
    assert_eq!(server.count(), 1);
}

#[test]
fn a_wait_for_the_lock_can_be_canceled() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"x"));
    let held = crate::gog::folder::lock_file(&f.paths.details_lock(), true, &|| false).unwrap();
    // Let go in the end, so a cancel that's ignored fails instead of hanging.
    let (done, wait) = std::sync::mpsc::channel::<()>();
    let holder = thread::spawn(move || {
        let _ = wait.recv_timeout(Duration::from_secs(5));
        drop(held);
    });
    let token = Token::new();
    let canceler = cancel_when(&token, || true);
    let outcome = f
        .online(&server.base)
        .ask(
            &Request::new(Source::Steam, URL),
            &mut || true,
            &mut |_| {},
            &token,
        )
        .unwrap();
    assert_eq!(outcome, Outcome::Canceled);
    assert!(canceler.join().unwrap().elapsed() < Duration::from_secs(1));
    drop(done);
    holder.join().unwrap();
    assert_eq!(server.count(), 0);
}

#[test]
fn a_wait_for_the_gap_can_be_canceled() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"x"));
    let online = f.online_with(&server.base, Duration::from_secs(20), TIME_LIMIT);
    body(ask(&online, Source::Steam));
    let state = f.state();
    let token = Token::new();
    let canceler = cancel_when(&token, || true);
    let mut waits = Vec::new();
    let outcome = online
        .ask(
            &Request::new(Source::Steam, URL),
            &mut || true,
            &mut |wait| waits.push(wait),
            &token,
        )
        .unwrap();
    assert_eq!(outcome, Outcome::Canceled);
    assert!(canceler.join().unwrap().elapsed() < Duration::from_secs(1));
    assert_eq!(waits, [Wait::Gap]);
    assert_eq!(server.count(), 1);
    assert_eq!(f.state(), state);
}

#[test]
fn a_request_can_be_canceled_before_and_during_its_answer() {
    for (before, pause) in [
        (Duration::from_secs(15), Duration::ZERO),
        (Duration::ZERO, Duration::from_millis(200)),
    ] {
        let f = Fixture::new();
        let server = Server::start(move |_, _| ok(&[b'x'; 1000]).after(before).drip(10, pause));
        let token = Token::new();
        let seen = std::sync::Arc::new(server);
        let arrived = seen.clone();
        let canceler = cancel_when(&token, move || arrived.count() > 0);
        let outcome = f
            .online(&seen.base)
            .ask(
                &Request::new(Source::Steam, URL),
                &mut || true,
                &mut |_| {},
                &token,
            )
            .unwrap();
        assert_eq!(outcome, Outcome::Canceled);
        assert!(canceler.join().unwrap().elapsed() < Duration::from_secs(1));
        // It was sent, so the next one still keeps its distance.
        assert!(f.state().contains("\"sending\":false"), "{}", f.state());
        assert!(!f.state().contains("\"last_end\":null"), "{}", f.state());
    }
}

#[test]
fn a_canceled_request_never_takes_a_turn() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"x"));
    let token = Token::new();
    token.cancel();
    let outcome = f
        .online(&server.base)
        .ask(
            &Request::new(Source::Steam, URL),
            &mut || panic!("asked"),
            &mut |_| panic!("waited"),
            &token,
        )
        .unwrap();
    assert_eq!(outcome, Outcome::Canceled);
    assert!(!f.paths.details_lock().exists());
}

#[test]
fn a_request_whose_sender_died_is_kept_away_from() {
    let f = Fixture::new();
    let server = Server::start(|_, before| {
        ok(b"x").after(if before == 0 {
            Duration::from_secs(15)
        } else {
            Duration::ZERO
        })
    });
    let mut child = spawn_child(&f, &server.base);
    server.wait_for(1);
    // Long enough ago that counting from its start would leave no gap.
    let gap = Duration::from_millis(600);
    thread::sleep(gap);
    child.kill().unwrap();
    child.wait().unwrap();
    let died = Instant::now();
    body(ask(
        &f.online_with(&server.base, gap, TIME_LIMIT),
        Source::Steam,
    ));
    let since = server.seen()[1].arrived.duration_since(died);
    assert!(since >= gap, "{since:?}");
}

#[test]
fn a_damaged_state_file_is_an_empty_one() {
    let f = Fixture::new();
    let server = Server::start(|_, _| ok(b"x"));
    let online = f.online_with(&server.base, Duration::from_secs(20), TIME_LIMIT);
    for damaged in ["", "{", "[]", "{\"last_end\":7}", "\u{0}\u{0}"] {
        f.write_state(damaged);
        body(ask(&online, Source::Steam));
        assert!(f.state().contains("\"sending\":false"), "{damaged:?}");
    }
    assert_eq!(server.count(), 5);
}

/// Asks and expects an error that names the state file, with nothing sent.
#[track_caller]
fn assert_state_stops_the_request(f: &Fixture) {
    let server = Server::start(|_, _| ok(b"x"));
    let error = f
        .online(&server.base)
        .ask(
            &Request::new(Source::Steam, URL),
            &mut || true,
            &mut |_| {},
            &Token::new(),
        )
        .unwrap_err();
    let path = f.paths.details_turns().display().to_string();
    assert!(error.to_string().contains(&path), "{error}");
    assert_eq!(server.count(), 0);
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn nothing_is_sent_when_the_state_cant_be_written() {
    // Root can write anywhere.
    if rustix::process::geteuid().is_root() {
        return;
    }
    let f = Fixture::new();
    // The lock and the state are there and open fine, but no new file is made
    // beside them.
    f.write_state("{}");
    fs::write(f.paths.details_lock(), "").unwrap();
    let locks = f.paths.details_lock().parent().unwrap().to_owned();
    set_mode(&locks, 0o500);
    assert_state_stops_the_request(&f);
    set_mode(&locks, 0o700);
    assert_eq!(f.state(), "{}");
}

#[test]
fn nothing_is_sent_when_the_state_cant_be_read() {
    // Root can read anything.
    if rustix::process::geteuid().is_root() {
        return;
    }
    let f = Fixture::new();
    let until = Timestamp::now() + SignedDuration::from_hours(1);
    let saved = format!("{{\"paused_until\":{{\"steam\":\"{until}\"}}}}");
    f.write_state(&saved);
    set_mode(&f.paths.details_turns(), 0o000);
    assert_state_stops_the_request(&f);
    set_mode(&f.paths.details_turns(), 0o600);
    assert_eq!(f.state(), saved);
}

#[test]
fn only_a_debug_build_reads_the_test_address() {
    for debug in [false, true] {
        for unset in [None, Some("")] {
            assert_eq!(Address::select(debug, unset).unwrap(), Address(None));
        }
    }
    let base = Some("http://127.0.0.1:9/");
    assert_eq!(Address::select(false, base).unwrap(), Address(None));
    let test = Address::select(true, base).unwrap();
    assert_eq!(
        test.place("https://store.example/a%2Fb/c?d=e%26f&g")
            .unwrap()
            .as_str(),
        "http://127.0.0.1:9/store.example/a%2Fb/c?d=e%26f&g"
    );
    // Never the real servers because of a typo.
    for refused in ["https://127.0.0.1:9", "file:///tmp", "not a url"] {
        assert!(Address::select(true, Some(refused)).is_err(), "{refused}");
    }
}

#[test]
fn a_test_address_counts_only_in_a_build_that_uses_it() {
    let base = "http://127.0.0.1:9";
    assert_eq!(is_test_address(Some(base)), cfg!(debug_assertions));
    for unused in [None, Some(""), Some("https://127.0.0.1:9")] {
        assert!(!is_test_address(unused), "{unused:?}");
    }
}

#[test]
#[should_panic(expected = "a test never asks a real source")]
fn no_test_can_ask_a_real_source() {
    let f = Fixture::new();
    let online = Online::at(&f.paths, Address(None), Duration::ZERO, TIME_LIMIT).unwrap();
    // A pause would stop it too, if it got that far.
    let until = Timestamp::now() + SignedDuration::from_hours(1);
    f.write_state(&format!("{{\"paused_until\":{{\"steam\":\"{until}\"}}}}"));
    ask(&online, Source::Steam);
}

#[test]
fn only_https_is_asked_for() {
    let test = Address::select(true, Some("http://127.0.0.1:9")).unwrap();
    for address in [Address(None), test] {
        assert!(address.place(URL).is_ok());
        for url in ["http://store.example/", "ftp://store.example/", "nonsense"] {
            assert!(address.place(url).is_err(), "{url}");
        }
    }
}

#[test]
fn the_app_and_the_terminal_get_the_real_limits() {
    let online = Online::new(&Fixture::new().paths).unwrap();
    assert_eq!(online.address, Address(None));
    assert_eq!(online.turns.gap, Duration::from_secs(2));
    assert_eq!(online.time_limit, Duration::from_secs(30));
}
