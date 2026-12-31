use super::*;
use crate::details::Answer;
use crate::text::Text;

fn now() -> Timestamp {
    "2027-01-15T12:00:00Z".parse().unwrap()
}

fn failed() -> Outcome {
    Outcome::Failed(Text::plain("no"))
}

#[test]
fn an_answer_lasts_a_month_and_failures_back_off_to_a_day() {
    let answer = Outcome::Answer(Answer {
        body: Vec::new(),
        etag: None,
    });
    for outcome in [answer, Outcome::Unchanged, Outcome::Unknown] {
        for failures in [0, 3] {
            assert_eq!(
                ask_again(&outcome, failures, now()),
                Some(now() + SignedDuration::from_hours(720))
            );
        }
    }
    for (failures, hours) in [
        (0, 1),
        (1, 1),
        (2, 2),
        (3, 4),
        (4, 8),
        (5, 16),
        (6, 24),
        (7, 24),
        (u32::MAX, 24),
    ] {
        assert_eq!(
            ask_again(&failed(), failures, now()),
            Some(now() + SignedDuration::from_hours(hours)),
            "{failures}"
        );
    }
}

#[test]
fn what_isnt_the_games_fault_leaves_its_time_alone() {
    let until = now();
    for outcome in [
        Outcome::SlowDown { until },
        Outcome::NoConnection { until },
        Outcome::Paused { until },
        Outcome::NotNeeded,
        Outcome::Canceled,
    ] {
        assert_eq!(ask_again(&outcome, 1, now()), None, "{outcome:?}");
    }
}

#[test]
fn a_time_further_ahead_than_its_count_allows_is_past() {
    let second = SignedDuration::from_secs(1);
    for (failures, hours) in [(0, 720), (1, 1), (2, 2), (5, 16), (6, 24), (90, 24)] {
        let longest = SignedDuration::from_hours(hours);
        assert!(!is_due(now() + longest, failures, now()), "{failures}");
        assert!(!is_due(now() + second, failures, now()), "{failures}");
        assert!(
            is_due(now() + longest + second, failures, now()),
            "{failures}"
        );
        assert!(is_due(now(), failures, now()), "{failures}");
        assert!(is_due(now() - longest, failures, now()), "{failures}");
    }
}

#[test]
fn retry_after_is_read_in_both_forms_and_kept_within_a_day() {
    for (said, seconds) in [
        (None, 3600),
        (Some("30"), 30),
        (Some(" 7200 "), 7200),
        (Some("86400"), 86400),
        (Some("86401"), 86400),
        (Some("99999999999999999999999"), 86400),
        (Some("Fri, 15 Jan 2027 14:30:00 GMT"), 9000),
        (Some("Sat, 15 Jan 2028 14:30:00 GMT"), 86400),
        // No wait at all, or nothing that can be read.
        (Some("0"), 3600),
        (Some("Fri, 15 Jan 2027 11:00:00 GMT"), 3600),
        (Some("-5"), 3600),
        (Some("1.5"), 3600),
        (Some(""), 3600),
        (Some("soon"), 3600),
    ] {
        assert_eq!(
            slow_down_until(said, now()),
            now() + SignedDuration::from_secs(seconds),
            "{said:?}"
        );
    }
}
