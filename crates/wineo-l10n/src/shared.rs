//! Words and numbers every front end shows, in the active language. In `en-US`
//! a size or a time matches core's formatter of the same name byte for byte
//! (`units::size`, `time::duration_hm`, `time::relative`, `time::day_label`),
//! which stay for core's own text.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::{EN_US, Language, active, speaking, tr};

/// A byte count in binary units, like `320 MiB`, rounded to one decimal
/// place.
pub fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < 5 {
        value /= 1024.0;
        unit += 1;
    }
    // Rounded to tenths, a number prints with at most one decimal place and
    // none when it's whole.
    let size = ((value * 10.0).round() / 10.0)
        .to_string()
        .replace('.', active().decimal.encode_utf8(&mut [0; 4]));
    match unit {
        0 => tr!("size-bytes", size = bytes),
        1 => tr!("size-kib", size = size),
        2 => tr!("size-mib", size = size),
        3 => tr!("size-gib", size = size),
        4 => tr!("size-tib", size = size),
        _ => tr!("size-pib", size = size),
    }
}

/// `size` in `language`, for core, which never reads the active one.
///
/// The pseudo-locale brackets what a front end words, and core's numbers go
/// inside a message that's bracketed already, so those stay plain.
pub fn size_in(language: &'static Language, bytes: u64) -> String {
    let language = if language.is_pseudo() {
        EN_US
    } else {
        language
    };
    speaking(language, || size(bytes))
}

/// A count that can be big, with its digits in threes, like `1,421`.
pub fn count(n: u64) -> String {
    count_in(active(), n)
}

/// `count` in `language`.
pub fn count_in(language: &Language, n: u64) -> String {
    let digits = n.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(language.thousands);
        }
        grouped.push(digit);
    }
    grouped
}

/// A duration in hours and minutes: `107 h 19 m`, `13 m` under an hour,
/// `95 h` on the hour, and `< 1 m` for time under a minute, so a short
/// session doesn't read as no play.
pub fn duration_hm(seconds: i64) -> String {
    if (1..60).contains(&seconds) {
        return tr!("duration-under-minute");
    }
    let minutes = seconds.max(0) / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    if hours == 0 {
        tr!("duration-minutes", minutes = minutes)
    } else if minutes == 0 {
        tr!("duration-hours", hours = hours)
    } else {
        tr!("duration-hours-minutes", hours = hours, minutes = minutes)
    }
}

/// How long ago `then` was, rounded down. A `then` in the future, from clock
/// skew, is 0 seconds ago.
pub fn relative(now: Timestamp, then: Timestamp) -> String {
    let secs = now.duration_since(then).as_secs().max(0);
    if secs < 60 {
        tr!("ago-seconds", count = secs)
    } else if secs < 3600 {
        tr!("ago-minutes", count = secs / 60)
    } else if secs < 48 * 3600 {
        tr!("ago-hours", count = secs / 3600)
    } else {
        tr!("ago-days", count = secs / 86400)
    }
}

/// Today, yesterday, or a bare date like `Sep 4`, for when something last
/// happened, in `tz`.
pub fn day_label(now: Timestamp, ts: Timestamp, tz: &TimeZone) -> String {
    let today = now.to_zoned(tz.clone()).date();
    let date = ts.to_zoned(tz.clone()).date();
    if date == today {
        tr!("day-today")
    } else if date == today.yesterday().unwrap_or(today) {
        tr!("day-yesterday")
    } else {
        tr!("day-date", month = date.month(), day = date.day())
    }
}

/// `day_label`, with the year on a date from another year. Yesterday stays a
/// word on New Year's Day.
pub fn day_label_with_year(now: Timestamp, ts: Timestamp, tz: &TimeZone) -> String {
    let today = now.to_zoned(tz.clone()).date();
    let day = ts.to_zoned(tz.clone()).date();
    if day.year() == today.year() || today.yesterday().is_ok_and(|yesterday| day == yesterday) {
        day_label(now, ts, tz)
    } else {
        date(day)
    }
}

/// A day in full, like `Sep 17, 2020`, for one that can be years ago.
pub fn date(date: Date) -> String {
    tr!(
        "day-date-year",
        month = date.month(),
        day = date.day(),
        year = date.year()
    )
}

/// The word that answers yes, like `yes` or Pirate English's `aye`. A
/// question also takes English's, so `y` always works.
pub fn yes() -> String {
    tr!("answer-yes")
}

/// The word that answers no.
pub fn no() -> String {
    tr!("answer-no")
}
