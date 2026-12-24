//! The front ends' shared sizes and times, against core's English formatters.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use wineo_l10n::shared;

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

#[test]
fn shared_helpers_match_cores_english_byte_for_byte() {
    let zones = [
        TimeZone::UTC,
        TimeZone::fixed(jiff::tz::offset(-7)),
        TimeZone::fixed(jiff::tz::offset(13)),
    ];
    let now = ts("2026-03-01T06:30:00Z");
    wineo_l10n::with_language("en-US", || {
        let mut bytes = vec![0, 1, 2, 999, 1023, 1024, 1025, 1536, 10_000, 1_048_575];
        bytes.extend([1_288_490_189, 2_254_857_830, 320 * 1024 * 1024, u64::MAX]);
        bytes.extend((0..64).map(|shift| 1_u64 << shift));
        bytes.extend((0..64).map(|shift| (1_u64 << shift).wrapping_mul(3) / 2));
        bytes.extend((1..200).map(|n| n * 1_234_567_891));
        for bytes in bytes {
            assert_eq!(shared::size(bytes), crate::units::size(bytes), "{bytes}");
        }
        let mut seconds = vec![i64::MIN, -5, 0, 1, 59, 60, 61, 119, 3599, 3600, 3660];
        seconds.extend([95 * 3600, 107 * 3600 + 19 * 60, i64::MAX]);
        seconds.extend((0..400).map(|n| n * 997));
        for seconds in seconds {
            assert_eq!(
                shared::duration_hm(seconds),
                crate::time::duration_hm(seconds),
                "{seconds}"
            );
        }
        let mut ago = vec![
            -100,
            0,
            1,
            59,
            60,
            61,
            3599,
            3600,
            47 * 3600 + 3599,
            48 * 3600,
        ];
        ago.extend((0..300).map(|n| n * 7919));
        ago.extend((0..200).map(|n| n * 86_399));
        for ago in ago {
            let then = now - jiff::SignedDuration::from_secs(ago);
            assert_eq!(
                shared::relative(now, then),
                crate::time::relative(now, then),
                "{ago}"
            );
        }
        for zone in &zones {
            // Clock skew can put a time after now.
            for hours in -72..(400 * 24) {
                let then = now - jiff::SignedDuration::from_hours(hours);
                assert_eq!(
                    shared::day_label(now, then, zone),
                    crate::time::day_label(now, then, zone),
                    "{hours} h before {now} in {zone:?}"
                );
            }
        }
    });
}
