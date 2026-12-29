//! Clocks and countdowns shown in public alerts (M3-05, EW8-OBS-096). No
//! GPUI, no renderer types and no reading of a clock: callers pass `Now`.
//!
//! A countdown to a time of day follows the wall clock, so a corrected clock
//! corrects it. One that runs for a while counts monotonic time from when its
//! alert was put up, so a corrected clock does not touch it.
use crate::{
    i18n::{Language, Msg},
    services::{Moment, Part},
};
use std::time::Duration;

/// Longest custom clock format.
pub const MAX_PATTERN: usize = 32;
/// Longest Countdown Timer (99:59:59).
pub const MAX_SECONDS: u32 = 99 * 3600 + 59 * 60 + 59;
pub const DAY: u32 = 24 * 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    /// Milliseconds since the Unix epoch.
    pub unix_ms: i64,
    /// Local time of day in seconds.
    pub second: u32,
}

impl Now {
    /// Reads the system time and its zone: for workers, never for a redraw.
    pub fn local() -> Self {
        Self::of(&chrono::Local::now())
    }

    fn of<Z: chrono::TimeZone>(time: &chrono::DateTime<Z>) -> Self {
        use chrono::Timelike;
        Self {
            unix_ms: time.timestamp_millis(),
            second: time.num_seconds_from_midnight(),
        }
    }
}

/// EW's clock formats, in its order; its seventh, custom, is any other text.
pub const CLOCKS: [&str; 6] = [
    "hh:nn",
    "hh:nn:ss",
    "hh:nn am/pm",
    "hh:nn:ss am/pm",
    "HH:NN",
    "HH:NN:SS",
];

/// EW's countdown formats, in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    MinutesSeconds,
    HoursMinutes,
    HoursMinutesSeconds,
    /// `hh:nn{ss}`: with seconds only in the last minute.
    HoursMinutesLastSeconds,
}

impl Format {
    pub const ALL: [Self; 4] = [
        Self::MinutesSeconds,
        Self::HoursMinutes,
        Self::HoursMinutesSeconds,
        Self::HoursMinutesLastSeconds,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::MinutesSeconds => "nn:ss",
            Self::HoursMinutes => "hh:nn",
            Self::HoursMinutesSeconds => "hh:nn:ss",
            Self::HoursMinutesLastSeconds => "hh:nn{ss}",
        }
    }

    /// Whole seconds left; negative once overrun.
    fn text(self, left: i64) -> String {
        let sign = if left < 0 { "-" } else { "" };
        let all = left.unsigned_abs();
        let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
        match self {
            // Without an hours field the minutes go on past 59.
            Self::MinutesSeconds => format!("{sign}{:02}:{seconds:02}", all / 60),
            Self::HoursMinutesLastSeconds if all >= 60 => format!("{sign}{hours:02}:{minutes:02}"),
            // No "-00:00" for the first minute over.
            Self::HoursMinutes if all < 60 => "00:00".into(),
            Self::HoursMinutes => format!("{sign}{hours:02}:{minutes:02}"),
            Self::HoursMinutesSeconds | Self::HoursMinutesLastSeconds => {
                format!("{sign}{hours:02}:{minutes:02}:{seconds:02}")
            }
        }
    }

    /// Like `text`, with whole days in words in front (EW: "3 days 22:59").
    fn text_with_days(self, left: i64, language: Language) -> String {
        let day = i64::from(DAY);
        if self == Self::MinutesSeconds || left < day {
            return self.text(left);
        }
        let days = left / day;
        let words = match days {
            1 => Msg::ClockDay,
            _ => Msg::ClockDays,
        };
        let words = match language {
            Language::English => words.english(),
            Language::Indonesian => words.indonesian(),
        };
        let time = match self {
            Self::HoursMinutesLastSeconds => Self::HoursMinutes,
            format => format,
        };
        words
            .replace("{days}", &days.to_string())
            .replace("{time}", &time.text(left % day))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A moment, in seconds since the Unix epoch.
    At(i64),
    /// Seconds after the alert was put up.
    After(u32),
    /// The start or end of a service; days are named in this language.
    Service(Part, Moment, Language),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Timer {
    /// The time of day in this format (`clock`).
    Clock(String),
    Countdown {
        target: Target,
        format: Format,
        /// Goes on below zero, and so never expires.
        overrun: bool,
    },
}

/// What a timer shows at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub text: String,
    pub expired: bool,
    /// Until it may read differently; `None`: never again.
    pub next: Option<Duration>,
}

impl Timer {
    pub fn is_valid(&self) -> bool {
        match self {
            Self::Clock(pattern) => is_pattern(pattern),
            Self::Countdown { target, .. } => match target {
                Target::At(second) => (0..=1 << 40).contains(second),
                Target::After(seconds) => (1..=MAX_SECONDS).contains(seconds),
                Target::Service(_, moment, _) => moment.is_valid(),
            },
        }
    }

    /// `up`: monotonic time since the alert was put up.
    pub fn read(&self, now: Now, up: Duration) -> Reading {
        let millis = |ms: i64| Some(Duration::from_millis(ms.max(1) as u64));
        match self {
            Self::Clock(pattern) => Reading {
                text: clock(pattern, now.second),
                expired: false,
                next: millis(1000 - now.unix_ms.rem_euclid(1000)),
            },
            Self::Countdown {
                target,
                format,
                overrun,
            } => {
                let (left, ends) = match target {
                    Target::At(second) => (second * 1000 - now.unix_ms, true),
                    Target::After(seconds) => {
                        (i64::from(*seconds) * 1000 - up.as_millis() as i64, true)
                    }
                    Target::Service(part, moment, _) => moment.left(*part, now.unix_ms),
                };
                let over = left <= 0 && !overrun;
                let expired = over && ends;
                // A started second counts whole, so zero shows at the end.
                let whole = if over { 0 } else { -(-left).div_euclid(1000) };
                let text = match target {
                    Target::Service(.., language) => format.text_with_days(whole, *language),
                    _ => format.text(whole),
                };
                let next = match left.rem_euclid(1000) {
                    0 => 1000,
                    rest => rest,
                };
                Reading {
                    text,
                    expired,
                    next: millis(next).filter(|_| !expired),
                }
            }
        }
    }
}

pub fn is_pattern(pattern: &str) -> bool {
    !pattern.trim().is_empty()
        && pattern.chars().count() <= MAX_PATTERN
        && !pattern.chars().any(char::is_control)
}

/// `second` of the day in a clock format: `hh` 12-hour, `HH` 24-hour, `nn` (or
/// `mm`) minutes, `ss` seconds, each also as one letter without the zero in
/// front, and `am/pm`. Anything else stands for itself.
pub fn clock(pattern: &str, second: u32) -> String {
    let (hour, minute, second) = (second / 3600 % 24, second / 60 % 60, second % 60);
    let half = (hour + 11) % 12 + 1;
    let mut text = String::new();
    let mut rest = pattern;
    while let Some(first) = rest.chars().next() {
        if let Some(mark) = rest.get(..5).filter(|m| m.eq_ignore_ascii_case("am/pm")) {
            let mark = if mark.starts_with('A') {
                ["AM", "PM"]
            } else {
                ["am", "pm"]
            };
            text.push_str(mark[usize::from(hour >= 12)]);
            rest = &rest[5..];
            continue;
        }
        let value = match first {
            'h' => half,
            'H' => hour,
            'n' | 'N' | 'm' | 'M' => minute,
            's' | 'S' => second,
            other => {
                text.push(other);
                rest = &rest[other.len_utf8()..];
                continue;
            }
        };
        let two = rest[1..].starts_with(first);
        if two {
            text.push_str(&format!("{value:02}"));
        } else {
            text.push_str(&value.to_string());
        }
        rest = &rest[1 + usize::from(two)..];
    }
    text
}

/// `second` of `date` in `zone`, in seconds since the Unix epoch.
pub fn moment<Z: chrono::TimeZone>(zone: &Z, date: chrono::NaiveDate, second: u32) -> Option<i64> {
    let time = date.and_hms_opt(0, 0, 0)? + chrono::Duration::seconds(i64::from(second));
    // A time the clocks skip is taken an hour later, as they show it.
    let local = |time| zone.from_local_datetime(&time).earliest();
    let at = local(time).or_else(|| local(time + chrono::Duration::hours(1)))?;
    Some(at.timestamp())
}

/// `h:m` or `h:m:s` of a day, in seconds.
pub fn time_of_day(text: &str) -> Option<u32> {
    let seconds = match numbers(text)?[..] {
        [h, m] if h < 24 && m < 60 => h * 3600 + m * 60,
        [h, m, s] if h < 24 && m < 60 && s < 60 => h * 3600 + m * 60 + s,
        _ => return None,
    };
    Some(seconds)
}

/// `m:s` or `h:m:s`, longer than nothing.
pub fn length(text: &str) -> Option<u32> {
    let seconds = match numbers(text)?[..] {
        [m, s] if s < 60 => m * 60 + s,
        [h, m, s] if m < 60 && s < 60 => h * 3600 + m * 60 + s,
        _ => return None,
    };
    (seconds > 0).then_some(seconds)
}

/// Two or three numbers of up to two digits between colons or dots.
fn numbers(text: &str) -> Option<Vec<u32>> {
    let part = |part: &str| {
        let part = part.trim();
        let digits = !part.is_empty() && part.len() <= 2;
        (digits && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    text.split([':', '.']).map(part).collect()
}

/// `hh:mm:ss`.
pub fn spelled(seconds: u32) -> String {
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}

/// The moment a countdown to `second` of the day ends when it is put up at
/// `now`: today or tomorrow. A time that passed within the last hour is still
/// today's, so a late start shows how late it is and not 23 hours.
pub fn target<Z: chrono::TimeZone>(now: &chrono::DateTime<Z>, second: u32) -> Target {
    let zone = now.timezone();
    let on = |days| {
        moment(
            &zone,
            now.date_naive() + chrono::Duration::days(days),
            second,
        )
    };
    let late = now.timestamp() - 3600;
    let at = [-1, 0, 1]
        .into_iter()
        .filter_map(on)
        .find(|at| *at > late)
        .unwrap_or(now.timestamp());
    Target::At(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone};

    fn now(unix_ms: i64) -> Now {
        Now { unix_ms, second: 0 }
    }

    fn countdown(target: Target, format: Format, overrun: bool) -> Timer {
        Timer::Countdown {
            target,
            format,
            overrun,
        }
    }

    #[test]
    fn clocks_follow_the_formats_of_the_manual() {
        // The manual's examples, all at 11:30:01 PM.
        let night = 23 * 3600 + 30 * 60 + 1;
        let shown = CLOCKS.map(|pattern| clock(pattern, night));
        assert_eq!(
            shown,
            [
                "11:30",
                "11:30:01",
                "11:30 pm",
                "11:30:01 pm",
                "23:30",
                "23:30:01"
            ]
        );
        // Midnight and noon are 12 on a 12-hour clock.
        assert_eq!(clock("hh:nn am/pm", 0), "12:00 am");
        assert_eq!(clock("hh:nn AM/PM", 12 * 3600), "12:00 PM");
        assert_eq!(clock("HH:NN", 0), "00:00");
        assert_eq!(clock("h.nn", 13 * 3600 + 5 * 60), "1.05");
        assert_eq!(clock("Pukul HH.mm", 7 * 3600 + 9 * 60), "Pukul 07.09");
        assert_eq!(clock("⏰ H:n:s", 3661), "⏰ 1:1:1");
        assert!(is_pattern("HH:NN") && !is_pattern(" ") && !is_pattern(&"h".repeat(33)));
    }

    #[test]
    fn a_countdown_starts_full_reaches_zero_at_the_end_and_then_expires_or_overruns() {
        let timer = countdown(Target::After(90), Format::MinutesSeconds, false);
        let read = |ms| timer.read(now(5), Duration::from_millis(ms));
        assert_eq!(read(0).text, "01:30");
        assert_eq!(read(1).text, "01:30");
        assert_eq!(read(1000).text, "01:29");
        // The next change is the next whole second of its own time.
        assert_eq!(read(400).next, Some(Duration::from_millis(600)));
        assert_eq!(read(1000).next, Some(Duration::from_millis(1000)));
        assert_eq!(
            (read(89_999).text.as_str(), read(89_999).expired),
            ("00:01", false)
        );
        let end = read(90_000);
        assert_eq!(
            (end.text.as_str(), end.expired, end.next),
            ("00:00", true, None)
        );
        assert_eq!(read(500_000).text, "00:00");

        let over = countdown(Target::After(90), Format::MinutesSeconds, true);
        let read = |ms| over.read(now(5), Duration::from_millis(ms));
        assert_eq!(
            (read(90_000).text.as_str(), read(90_000).expired),
            ("00:00", false)
        );
        assert_eq!(read(90_999).text, "00:00");
        assert_eq!(read(91_000).text, "-00:01");
        assert_eq!(read(91_250).next, Some(Duration::from_millis(750)));
        assert_eq!(read(90_000 + 125_000).text, "-02:05");
    }

    #[test]
    fn a_countdown_to_a_moment_follows_a_corrected_clock_and_one_for_a_while_does_not() {
        let moment = countdown(Target::At(1_000), Format::HoursMinutesSeconds, false);
        let up = Duration::from_secs(5);
        assert_eq!(moment.read(now(990_000), up).text, "00:00:10");
        assert_eq!(moment.read(now(930_000), up).text, "00:01:10");
        let expired = |ms| moment.read(now(ms), up).expired;
        assert!(!expired(999_999) && expired(1_000_000));
        let period = countdown(Target::After(65), Format::HoursMinutesSeconds, false);
        for ms in [0, 990_000] {
            assert_eq!(period.read(now(ms), up).text, "00:01:00");
        }
    }

    #[test]
    fn countdown_formats_differ_at_the_hour_and_in_the_last_minute() {
        let at = |left| Format::ALL.map(|format| format.text(left));
        assert_eq!(at(5_400), ["90:00", "01:30", "01:30:00", "01:30"]);
        assert_eq!(at(60), ["01:00", "00:01", "00:01:00", "00:01"]);
        assert_eq!(at(59), ["00:59", "00:00", "00:00:59", "00:00:59"]);
        assert_eq!(at(-59), ["-00:59", "00:00", "-00:00:59", "-00:00:59"]);
        assert_eq!(at(-3_660), ["-61:00", "-01:01", "-01:01:00", "-01:01"]);
    }

    #[test]
    fn a_time_of_day_is_the_coming_one_unless_it_just_passed() {
        // UTC+7, so the local day differs from the day in UTC.
        let zone = FixedOffset::east_opt(7 * 3600).unwrap();
        let at = |hour, minute| {
            zone.with_ymd_and_hms(2026, 12, 31, hour, minute, 0)
                .unwrap()
        };
        let ends = |now, second| {
            let Target::At(at) = target(&now, second) else {
                panic!("a moment");
            };
            at
        };
        let ten = 10 * 3600;
        assert_eq!(ends(at(6, 0), ten), at(10, 0).timestamp());
        assert_eq!(ends(at(10, 30), ten), at(10, 0).timestamp());
        let tomorrow = at(10, 0).timestamp() + i64::from(DAY);
        assert_eq!(ends(at(11, 0), ten), tomorrow);
        assert_eq!(ends(at(11, 30), ten), tomorrow);
        // New Year's Eve: midnight is tomorrow's, also just after it passed.
        let midnight = at(0, 0).timestamp() + i64::from(DAY);
        assert_eq!(ends(at(23, 30), 0), midnight);
        let after = zone.with_ymd_and_hms(2027, 1, 1, 0, 10, 0).unwrap();
        assert_eq!(ends(after, 0), midnight);
        assert_eq!(ends(after, DAY - 60), at(23, 59).timestamp());
        assert_eq!(Now::of(&at(23, 30)).second, 23 * 3600 + 30 * 60);
    }
    #[test]
    fn a_service_countdown_names_days_and_goes_from_the_start_to_the_end() {
        // A service of one and a half hours; its last half hour is counted.
        let moment = Moment {
            start: 1_000_000,
            end: 1_005_400,
        };
        let timer = |part, format, overrun, language| {
            let target = Target::Service(part, moment, language);
            countdown(target, format, overrun)
        };
        let read = |timer: &Timer, second: i64| {
            timer.read(now((1_000_000 + second) * 1000), Duration::ZERO)
        };
        let day = i64::from(DAY);
        let start = timer(
            Part::Start,
            Format::HoursMinutesLastSeconds,
            false,
            Language::English,
        );
        // EW's own picture reads "3 days 22:59".
        let ahead = -(3 * day + 22 * 3600 + 59 * 60);
        assert_eq!(read(&start, ahead).text, "3 days 22:59");
        assert_eq!(read(&start, -day - 30).text, "1 day 00:00");
        assert_eq!(read(&start, -day + 1).text, "23:59");
        assert_eq!(read(&start, -59).text, "00:00:59");
        assert!(read(&start, 0).expired);
        let days = timer(
            Part::Start,
            Format::HoursMinutesSeconds,
            false,
            Language::Indonesian,
        );
        assert_eq!(read(&days, -2 * day - 1).text, "2 hari 00:00:01");

        let either = |overrun| {
            let format = Format::MinutesSeconds;
            timer(Part::Either, format, overrun, Language::English)
        };
        let shown = |overrun, second| read(&either(overrun), second).text;
        assert_eq!(shown(false, -5), "00:05");
        // Begun, and the end is not counted yet: over, but not at its end.
        let begun = read(&either(false), 60);
        assert_eq!((begun.text.as_str(), begun.expired), ("00:00", false));
        assert_eq!(begun.next, Some(Duration::from_secs(1)));
        assert_eq!(shown(true, 60), "-01:00");
        assert_eq!(shown(false, 3600), "30:00");
        let end = read(&either(false), 5400);
        assert_eq!((end.text.as_str(), end.expired), ("00:00", true));
        assert!(!read(&either(true), 5460).expired);
        assert_eq!(shown(true, 5460), "-01:00");
    }

    #[test]
    fn times_are_read_as_people_type_them() {
        assert_eq!(time_of_day("10:00"), Some(36_000));
        assert_eq!(time_of_day(" 9.30 "), Some(34_200));
        assert_eq!(time_of_day("23:59:59"), Some(86_399));
        for bad in [
            "", "10", "24:00", "10:60", "10:00:60", "1:2:3:4", "a:b", "-1:00", "100:00",
        ] {
            assert_eq!(time_of_day(bad), None, "{bad}");
        }
        // Two parts of a length are minutes and seconds.
        assert_eq!(length("05:00"), Some(300));
        assert_eq!(length("90:00"), Some(5_400));
        assert_eq!(length("01:30:00"), Some(5_400));
        assert_eq!(length("99:59:59"), Some(MAX_SECONDS));
        for bad in ["00:00", "00:00:00", "5", "05:60", "01:60:00"] {
            assert_eq!(length(bad), None, "{bad}");
        }
        assert_eq!(spelled(5_400), "01:30:00");
    }
}
