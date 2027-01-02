use std::fs;

use jiff::SignedDuration;
use tempfile::TempDir;

use super::super::request::Address;
use super::super::tests::server::{Reply, Server};
use super::*;
use crate::environment::Environment;
use std::time::Duration;

const HADES: &[u8] = include_bytes!("../../../tests/protondb-fixtures/1145360.json");
const CYBERPUNK: &[u8] = include_bytes!("../../../tests/protondb-fixtures/1091500.json");
const FEW: &[u8] = include_bytes!("../../../tests/protondb-fixtures/2067160.json");
const PENDING: &[u8] = include_bytes!("../../../tests/protondb-fixtures/4113810.json");
const NOT_FOUND: &[u8] = include_bytes!("../../../tests/protondb-fixtures/404.html");

struct Fixture {
    _root: TempDir,
    paths: Paths,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
        Self { _root: root, paths }
    }

    fn online(&self, base: &str) -> Online {
        let address = Address::select(true, Some(base)).unwrap();
        let limit = Duration::from_secs(30);
        Online::at(&self.paths, address, Duration::ZERO, limit).unwrap()
    }

    fn ask(&self, online: &Online) -> (End, Option<RatingReport>) {
        let mut report = None;
        let end = online
            .ask_rating(
                7,
                &mut || true,
                &mut |_| {},
                &mut |said| report = Some(said),
                &Token::new(),
            )
            .unwrap();
        (end, report)
    }
}

fn hours(hours: i64) -> SignedDuration {
    SignedDuration::from_hours(hours)
}

fn rating(tier: Tier, recent: Option<Tier>, reports: u64) -> Rating {
    Rating::Rated {
        tier,
        recent,
        reports,
    }
}

#[test]
fn real_answers() {
    use Tier::{Gold, Platinum};
    for (body, expected) in [
        (HADES, rating(Platinum, Some(Platinum), 768)),
        (CYBERPUNK, rating(Gold, Some(Platinum), 2842)),
        (FEW, rating(Platinum, Some(Platinum), 5)),
        (PENDING, Rating::Pending { reports: 2 }),
    ] {
        assert_eq!(parse(body), Some(expected));
    }
    assert_eq!(parse(NOT_FOUND), None);
}

#[test]
fn every_tier_and_what_is_not_one() {
    use Tier::{Borked, Bronze, Gold, Platinum, Silver};
    for (body, expected) in [
        (
            r#"{"tier":"silver","total":1}"#,
            Some(rating(Silver, None, 1)),
        ),
        (
            r#"{"tier":"bronze","trendingTier":"gold","total":9}"#,
            Some(rating(Bronze, Some(Gold), 9)),
        ),
        (
            r#"{"tier":"borked","trendingTier":"native","total":9}"#,
            Some(rating(Borked, None, 9)),
        ),
        (
            r#"{"tier":"platinum","trendingTier":"pending","total":9}"#,
            Some(rating(Platinum, None, 9)),
        ),
        (
            r#"{"tier":"gold","trendingTier":5,"total":9}"#,
            Some(rating(Gold, None, 9)),
        ),
        (
            r#"{"tier":"gold","total":0}"#,
            Some(Rating::Pending { reports: 0 }),
        ),
        (r#"{"tier":"diamond","total":9}"#, Some(Rating::OtherTier)),
        (r#"{"tier":"gold"}"#, None),
        (r#"{"tier":"gold","total":-1}"#, None),
        (r#"{"tier":"gold","total":"9"}"#, None),
        (r#"{"total":9}"#, None),
        (r#"{"tier":null,"total":9}"#, None),
        ("[]", None),
        ("", None),
    ] {
        assert_eq!(parse(body.as_bytes()), expected, "{body}");
    }
}

#[test]
fn an_answer_is_saved_with_its_number_and_asked_again_in_a_week() {
    for (status, body, expected, answered) in [
        (
            200,
            HADES,
            rating(Tier::Platinum, Some(Tier::Platinum), 768),
            Answered::Found,
        ),
        (
            200,
            PENDING,
            Rating::Pending { reports: 2 },
            Answered::Found,
        ),
        (404, NOT_FOUND, Rating::NoReports, Answered::Unknown),
        (
            200,
            br#"{"tier":"diamond","total":9}"#,
            Rating::OtherTier,
            Answered::Found,
        ),
    ] {
        let f = Fixture::new();
        // Whatever was known before, this is what it says now.
        let before = Ok(rating(Tier::Borked, None, 1));
        keep(&f.paths, 7, before, Timestamp::now() - hours(24 * 9));
        let server = Server::start(move |_, _| Reply::new(status, &[], body));
        let (end, report) = f.ask(&f.online(&server.base));
        let report = report.unwrap();
        assert_eq!(
            (end, report.answered, report.app_id),
            (End::Done, answered, 7)
        );
        assert_eq!(report.unsaved, None);
        assert_eq!(
            server.seen()[0].target,
            "/www.protondb.com/api/v1/reports/summaries/7.json"
        );
        let saved = load(&f.paths, 7).unwrap();
        assert_eq!(saved, report.saved);
        let RatingCopy { fetched, rating } = saved.copy.clone().unwrap();
        assert_eq!(rating, expected);
        assert_eq!(saved.ask_again, fetched + hours(24 * 7));
        assert!(!saved.is_due(fetched + hours(24 * 7 - 1)));
        assert!(saved.is_due(fetched + hours(24 * 7)));
        // The clock was set back since.
        assert!(saved.is_due(fetched - hours(1)));
    }
}

#[test]
fn a_failure_keeps_the_rating_and_waits_longer_each_time() {
    for reply in [
        Reply::new(500, &[], b""),
        Reply::new(200, &[], NOT_FOUND),
        Reply::new(200, &[], b"{}"),
    ] {
        let f = Fixture::new();
        let server = Server::start(move |_, _| reply.clone());
        let online = f.online(&server.base);
        let (_, report) = f.ask(&online);
        assert!(matches!(report.unwrap().answered, Answered::Failed(_)));
        let saved = load(&f.paths, 7).unwrap();
        assert_eq!((saved.copy, saved.failures), (None, 1));

        let old = Ok(rating(Tier::Gold, None, 3));
        let (old, _) = keep(&f.paths, 7, old, Timestamp::now() - hours(24 * 9));
        for (failures, wait) in [(1, 1), (2, 2), (3, 4)] {
            let began = Timestamp::now();
            f.ask(&online);
            let saved = load(&f.paths, 7).unwrap();
            assert_eq!((&saved.copy, saved.failures), (&old.copy, failures));
            assert!(!saved.is_due(began + hours(wait) - SignedDuration::from_mins(1)));
            assert!(saved.is_due(Timestamp::now() + hours(wait)));
        }
    }
}

#[test]
fn a_source_that_has_to_wait_leaves_the_game_alone() {
    for status in [403, 429] {
        let f = Fixture::new();
        let server = Server::start(move |_, _| Reply::new(status, &[], b""));
        let (end, report) = f.ask(&f.online(&server.base));
        assert!(matches!(end, End::SlowDown { .. }), "{end:?}");
        assert!(report.is_none());
        assert_eq!(load(&f.paths, 7), None);
        let (end, _) = f.ask(&f.online(&server.base));
        assert!(matches!(end, End::Paused { .. }), "{end:?}");
        assert_eq!(server.count(), 1);
    }
}

#[test]
fn a_file_about_another_number_or_damaged_is_none() {
    let f = Fixture::new();
    keep(&f.paths, 7, Ok(Rating::NoReports), Timestamp::now());
    fs::copy(path(&f.paths, 7), path(&f.paths, 8)).unwrap();
    assert!(load(&f.paths, 7).is_some());
    assert_eq!(load(&f.paths, 8), None);
    fs::write(path(&f.paths, 7), "{").unwrap();
    assert_eq!(load(&f.paths, 7), None);
}

fn config(paths: &Paths, text: &str) -> EnvironmentConfig {
    let file = paths.environment_config("game");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, format!("schema_version = 1\n{text}")).unwrap();
    Environment::load(paths, "game").unwrap().config
}

const WINE: &str = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";
const STEAM: &str = "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"7\"\n";

#[test]
fn games_that_run_through_wine_or_proton_get_one() {
    let f = Fixture::new();
    let gog = format!("{WINE}gog_id = \"1\"\n");
    let emulated = "kind = \"native\"\n[emulation]\nemulator = \"dolphin\"\nrom = \"/rom.iso\"\n";
    for (text, platform, expected) in [
        (WINE, None, true),
        (&gog, None, true),
        ("kind = \"native\"\n", None, false),
        ("kind = \"native\"\ngog_id = \"1\"\n", None, false),
        (emulated, None, false),
        (STEAM, None, true),
        (STEAM, Some(Platform::Windows), true),
        (STEAM, Some(Platform::Native), false),
    ] {
        let config = config(&f.paths, text);
        let can = |capabilities| can_be_rated_on(capabilities, &config, platform);
        assert_eq!(can(Capabilities::LINUX), expected, "{text} {platform:?}");
        assert!(!can(Capabilities::MACOS), "{text}");
    }
}

#[test]
fn what_is_shown_is_the_rating_of_the_games_own_number() {
    let f = Fixture::new();
    let rated_by = |capabilities, config: &_, platform| {
        rated_on(capabilities, &f.paths, Game::new(config, None), platform)
    };
    let rated = |config: &_, platform| rated_by(Capabilities::LINUX, config, platform);
    let gold = rating(Tier::Gold, None, 3);
    let steam = config(&f.paths, STEAM);
    let shown = rated(&steam, None).unwrap();
    assert_eq!(
        (shown.app_id, shown.from, shown.rating),
        (7, NumberFrom::Steam, None)
    );
    keep(&f.paths, 7, Ok(gold), Timestamp::now());
    let shown = rated(&steam, None).unwrap();
    assert_eq!(shown.rating.unwrap().rating, gold);
    assert_eq!(rated(&steam, Some(Platform::Native)), None);
    let wine = config(&f.paths, &format!("{WINE}gog_id = \"1\"\n"));
    assert_eq!(rated(&wine, None), None);
    let on_a_mac = rated_by(Capabilities::MACOS, &steam, None);
    assert_eq!(on_a_mac, None);
}
