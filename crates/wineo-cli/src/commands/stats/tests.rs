use jiff::tz::TimeZone;
use wineo_core::stats::{Longest, Source};

use super::*;

fn at(s: &str) -> Timestamp {
    s.parse().unwrap()
}

fn played(source: Source) -> Summary {
    Summary {
        seconds: 7200,
        sessions: 2,
        average_seconds: None,
        longest: Some(Longest {
            seconds: 3600,
            started_at: at("2024-09-20T12:00:00Z"),
        }),
        first_played: Some(at("2025-09-12T12:00:00Z")),
        last_played: Some(at("2024-10-01T12:00:00Z")),
        this_week_seconds: 0,
        this_month_seconds: 0,
        running: false,
        imported_seconds: 0,
        source,
        playtime_unknown: false,
        targets: Vec::new(),
    }
}

fn render(summary: &Summary) -> String {
    let now = at("2026-09-16T12:00:00Z");
    render_named("game", None, summary, now, &TimeZone::UTC)
}

#[test]
fn one_environments_days_from_other_years_have_their_years() {
    let shown = render(&played(Source::Wineo));
    for line in [
        "  longest     1 h, Sep 20, 2024\n",
        "  first       Sep 12, 2025\n",
        "  last        Oct 1, 2024\n",
    ] {
        assert!(shown.contains(line), "{shown}");
    }
    assert_eq!(
        render(&played(Source::Steam)),
        "game\n  played      2 h on Steam, last Oct 1, 2024\n"
    );
}
