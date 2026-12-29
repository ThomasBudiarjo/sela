//! Service intervals (M3-05, EW8-OBS-097): when services start and stop each
//! week, and which of them a countdown is about.
use crate::{clocks, i18n::Language};
use chrono::{DateTime, Datelike, Duration, TimeZone, Weekday};

pub const MAX_SERVICES: usize = 20;
/// Monday first, as EW lists them.
pub const DAYS: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];
/// Seconds a countdown put up late still counts from what it is late for.
pub const LATE: i64 = 3600;
/// The countdown to the end begins at this many seconds, or at a third of the
/// service when that is more (EW8-OBS-096).
const END_LEAD: i64 = 15 * 60;

/// One service of every week; times are seconds of the local day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Service {
    pub day: Weekday,
    pub start: u32,
    /// Earlier than `start`: on the next day.
    pub stop: u32,
}

impl Service {
    pub fn is_valid(&self) -> bool {
        self.start < clocks::DAY && self.stop < clocks::DAY && self.start != self.stop
    }

    /// `Sun 10:00:00 12:00:00`, as the settings file has it.
    pub fn render(&self) -> String {
        let (start, stop) = (clocks::spelled(self.start), clocks::spelled(self.stop));
        format!("{} {start} {stop}", self.day)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(' ');
        let service = Self {
            day: parts.next()?.parse().ok()?,
            start: clocks::time_of_day(parts.next()?)?,
            stop: clocks::time_of_day(parts.next()?)?,
        };
        (parts.next().is_none() && service.is_valid()).then_some(service)
    }
}

/// The part of a service a countdown runs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Start,
    End,
    /// To the start, and once the end is near, to the end.
    Either,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Start, Self::End, Self::Either];
}

/// One service on its date, in seconds since the Unix epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub start: i64,
    pub end: i64,
}

impl Moment {
    pub fn is_valid(&self) -> bool {
        0 <= self.start && self.start < self.end && self.end <= 1 << 40
    }

    /// Milliseconds a countdown shows at `unix_ms`, and whether its zero is
    /// the end of what it counts to.
    pub fn left(&self, part: Part, unix_ms: i64) -> (i64, bool) {
        let (start, end) = (self.start * 1000 - unix_ms, self.end * 1000 - unix_ms);
        let length = self.end - self.start;
        let lead = (length / 3).max(END_LEAD).min(length) * 1000;
        match part {
            Part::Start => (start, true),
            Part::Either if end > lead => (start, false),
            // It waits at its first value until the end is that near.
            Part::End => (end.min(lead), true),
            Part::Either => (end, true),
        }
    }
}

/// The services of a profile, and the language of the words in a countdown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Services {
    pub list: Vec<Service>,
    pub language: Language,
}

impl Services {
    pub fn are_valid(&self) -> bool {
        self.list.len() <= MAX_SERVICES && self.list.iter().all(Service::is_valid)
    }

    /// The service a countdown to `part` is about at `now`: one that is
    /// running, else the nearest, whether that is to come or passed less than
    /// `late` seconds ago.
    pub fn nearest<Z: TimeZone>(&self, part: Part, late: i64, now: &DateTime<Z>) -> Option<Moment> {
        let (zone, today, second) = (now.timezone(), now.date_naive(), now.timestamp());
        // From yesterday, for a service that ends after midnight.
        let days = (-1..=7).map(|days| today + Duration::days(days));
        days.flat_map(|date| {
            let held = self.list.iter().filter(move |s| s.day == date.weekday());
            held.map(move |service| (date, service))
        })
        .filter_map(|(date, service)| {
            let stops = date + Duration::days(i64::from(service.stop < service.start));
            let moment = Moment {
                start: clocks::moment(&zone, date, service.start)?,
                end: clocks::moment(&zone, stops, service.stop)?,
            };
            let (from, to) = match part {
                Part::Start => (moment.start, moment.start),
                Part::End => (moment.end, moment.end),
                Part::Either => (moment.start, moment.end),
            };
            let away = (from - second).max(second - to).max(0);
            // Clocks set forward can swallow a whole service.
            (moment.is_valid() && second - to < late).then_some((away, moment.end, moment))
        })
        .min_by_key(|(away, end, _)| (*away, *end))
        .map(|(_, _, moment)| moment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    const HOUR: u32 = 3600;

    fn service(day: Weekday, start: u32, stop: u32) -> Service {
        Service { day, start, stop }
    }

    /// 2026-12-27 is a Sunday; UTC+7, so the local day differs from UTC's.
    fn at(day: u32, hour: u32, minute: u32) -> DateTime<FixedOffset> {
        let zone = FixedOffset::east_opt(7 * 3600).unwrap();
        zone.with_ymd_and_hms(2026, 12, day, hour, minute, 0)
            .unwrap()
    }

    #[test]
    fn the_nearest_service_is_the_one_to_come_or_just_begun() {
        let services = Services {
            list: vec![
                service(Weekday::Sun, 9 * HOUR, 10 * HOUR),
                service(Weekday::Sun, 10 * HOUR + 1800, 12 * HOUR),
                service(Weekday::Wed, 19 * HOUR, 20 * HOUR),
            ],
            ..Services::default()
        };
        let start = |now| services.nearest(Part::Start, LATE, &now).unwrap().start;
        let first = at(27, 9, 0).timestamp();
        let second = at(27, 10, 30).timestamp();
        assert_eq!(start(at(26, 9, 0)), first);
        assert_eq!(start(at(27, 9, 20)), first, "20 late, 70 to go");
        assert_eq!(start(at(27, 9, 50)), second, "50 late, 40 to go");
        assert_eq!(start(at(27, 11, 29)), second, "59 late");
        assert_eq!(start(at(27, 11, 30)), at(30, 19, 0).timestamp());
        // After the last one of the week, the first of the next.
        let last = [service(Weekday::Sun, 9 * HOUR, 10 * HOUR)];
        let weekly = Services {
            list: last.into(),
            ..Services::default()
        };
        let next = weekly.nearest(Part::Start, LATE, &at(20, 12, 0)).unwrap();
        assert_eq!(next.start, first);

        let end = |part, now| services.nearest(part, LATE, &now).unwrap().end;
        assert_eq!(
            end(Part::End, at(27, 9, 50)),
            at(27, 10, 0).timestamp(),
            "the end of the running one"
        );
        // Between two services: 5 minutes after one, 25 before the next.
        let first_end = at(27, 10, 0).timestamp();
        assert_eq!(end(Part::Either, at(27, 10, 5)), first_end);
        assert_eq!(end(Part::Either, at(27, 10, 20)), at(27, 12, 0).timestamp());
        assert_eq!(
            Services::default().nearest(Part::End, LATE, &at(27, 9, 0)),
            None
        );
    }

    #[test]
    fn a_service_over_midnight_ends_the_next_day() {
        let services = Services {
            list: vec![service(Weekday::Thu, 23 * HOUR, HOUR / 2)],
            ..Services::default()
        };
        // New Year's Eve 2026 is a Thursday.
        let now = at(31, 23, 50) + Duration::minutes(20);
        let found = services.nearest(Part::Either, LATE, &now).unwrap();
        assert_eq!(found.start, at(31, 23, 0).timestamp());
        assert_eq!(found.end - found.start, 5400);
    }

    #[test]
    fn the_end_is_counted_from_a_quarter_hour_or_a_third() {
        let long = Moment {
            start: 100_000,
            end: 100_000 + 3 * 3600,
        };
        let at = |second: i64| (100_000 + second) * 1000;
        // A three hour service: its last hour.
        assert_eq!(long.left(Part::Either, at(-60)), (60_000, false));
        assert_eq!(long.left(Part::Either, at(7199)), (-7_199_000, false));
        assert_eq!(long.left(Part::Either, at(7200)), (3_600_000, true));
        assert_eq!(long.left(Part::End, at(0)), (3_600_000, true));
        assert_eq!(long.left(Part::End, at(7260)), (3_540_000, true));
        assert_eq!(long.left(Part::Start, at(60)), (-60_000, true));
        // Half an hour: a quarter hour is more than a third.
        let short = Moment {
            start: 100_000,
            end: 100_000 + 1800,
        };
        assert!(!short.left(Part::Either, at(899)).1);
        assert_eq!(short.left(Part::Either, at(900)), (900_000, true));
        // Ten minutes: all of it.
        let brief = Moment {
            start: 100_000,
            end: 100_000 + 600,
        };
        assert_eq!(brief.left(Part::Either, at(0)), (600_000, true));
        assert_eq!(brief.left(Part::Either, at(-1)), (1000, false));
    }

    #[test]
    fn a_line_of_the_settings_file_is_read_as_it_was_written() {
        let sunday = service(Weekday::Sun, 36_000, 46_799);
        assert_eq!(sunday.render(), "Sun 10:00:00 12:59:59");
        for service in DAYS.map(|day| service(day, 0, 1)) {
            assert_eq!(Service::parse(&service.render()), Some(service));
        }
        for bad in [
            "",
            "Sun",
            "Sun 10:00:00",
            "Sun 10:00:00 10:00:00",
            "Sun 10:00:00 24:00:00",
            "Someday 10:00:00 12:00:00",
            "Sun 10:00:00 12:00:00 x",
        ] {
            assert_eq!(Service::parse(bad), None, "{bad}");
        }
    }
}
