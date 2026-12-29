//! Tokens (M3-05, EW8-OBS-096): named clocks, countdowns and blanks that a
//! template's message mentions as `{Name}`. They are resolved when the message
//! is put up; a name no token has stays as it was typed.
use super::{MARK, MAX_TIMERS, Message, clean};
use crate::{
    clocks::{self, Format, Now, Timer},
    services::{self, Part, Services},
    storage::Id,
};
use std::time::Duration;

pub const MAX_TOKENS: usize = 100;
pub const MAX_NAME_CHARS: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Asked for each time a template with it is used.
    Text,
    /// The time of day in this format.
    Clock(String),
    /// Countdown to the start or end of a service.
    Service {
        part: Part,
        format: Format,
        overrun: bool,
    },
    /// Countdown to a time of day, in seconds since midnight.
    Time {
        second: u32,
        format: Format,
        overrun: bool,
    },
    /// Countdown of this many seconds, from when the message is put up.
    Period {
        seconds: u32,
        format: Format,
        overrun: bool,
    },
}

impl Kind {
    /// It can end a message ("until a token expires").
    pub fn expires(&self) -> bool {
        matches!(
            self,
            Self::Service { overrun: false, .. }
                | Self::Time { overrun: false, .. }
                | Self::Period { overrun: false, .. }
        )
    }

    /// `None` for a blank, and to a service when there is none.
    pub fn timer<Z: chrono::TimeZone>(
        &self,
        known: &Services,
        now: &chrono::DateTime<Z>,
    ) -> Option<Timer> {
        Some(match self {
            Self::Text => return None,
            Self::Clock(pattern) => Timer::Clock(pattern.clone()),
            Self::Service {
                part,
                format,
                overrun,
            } => Timer::Countdown {
                target: clocks::Target::Service(
                    *part,
                    known.nearest(*part, services::LATE, now)?,
                    known.language,
                ),
                format: *format,
                overrun: *overrun,
            },
            Self::Time {
                second,
                format,
                overrun,
            } => Timer::Countdown {
                target: clocks::target(now, *second),
                format: *format,
                overrun: *overrun,
            },
            Self::Period {
                seconds,
                format,
                overrun,
            } => Timer::Countdown {
                target: clocks::Target::After(*seconds),
                format: *format,
                overrun: *overrun,
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub id: Id,
    pub name: String,
    pub kind: Kind,
}

impl Token {
    pub fn is_valid(&self) -> bool {
        is_name(&self.name)
            && match &self.kind {
                Kind::Text | Kind::Service { .. } => true,
                Kind::Clock(pattern) => clocks::is_pattern(pattern),
                Kind::Time { second, .. } => *second < clocks::DAY,
                Kind::Period { seconds, .. } => (1..=clocks::MAX_SECONDS).contains(seconds),
            }
    }

    fn is_called(&self, name: &str) -> bool {
        self.name.to_lowercase() == name.to_lowercase()
    }
}

/// Usable between braces.
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && clean(name, MAX_NAME_CHARS) == name && !name.contains(['{', '}'])
}

/// The token called `name`, without regard to capitals.
pub fn find<'a>(tokens: &'a [Token], name: &str) -> Option<&'a Token> {
    tokens.iter().find(|token| token.is_called(name))
}

/// By name, as the drop-down lists them.
pub fn sort(list: &mut [Token]) {
    list.sort_by_cached_key(|t| (t.name.to_lowercase(), t.id.0));
}

/// `text` cut at its tokens: each part is the text before a token, and the
/// token; the last part has none.
fn parts<'a>(text: &'a str, tokens: &'a [Token]) -> Vec<(&'a str, Option<&'a Token>)> {
    let (mut parts, mut start, mut from) = (Vec::new(), 0, 0);
    while let Some(open) = text[from..].find('{').map(|at| from + at) {
        from = open + 1;
        let end = text[from..].find('}').map(|at| from + at);
        if let Some(end) = end
            && let Some(token) = find(tokens, &text[from..end])
        {
            parts.push((&text[start..open], Some(token)));
            from = end + 1;
            start = from;
        }
    }
    parts.push((&text[start..], None));
    parts
}

/// The tokens `text` mentions, each once, in order.
pub fn used<'a>(text: &'a str, tokens: &'a [Token]) -> Vec<&'a Token> {
    let mut used: Vec<&Token> = Vec::new();
    for token in parts(text, tokens).into_iter().filter_map(|(_, t)| t) {
        if !used.contains(&token) {
            used.push(token);
        }
    }
    used
}

/// `text` after its token `old` was given the name `new`.
pub fn renamed(text: &str, old: &Token, new: &str) -> String {
    parts(text, std::slice::from_ref(old))
        .into_iter()
        .map(|(before, token)| match token {
            Some(_) => format!("{before}{{{new}}}"),
            None => before.to_owned(),
        })
        .collect()
}

/// A message with its tokens resolved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filled {
    /// As sent: `MARK` stands for each timer.
    pub text: String,
    /// As the operator lists it: a timer shows its name.
    pub label: String,
    pub timers: Vec<Timer>,
    /// The timer whose end is the message's end.
    pub until: Option<u8>,
}

/// Puts the typed texts and the timers in the places of their tokens. Timers
/// past `MAX_TIMERS` stay names.
pub fn fill<Z: chrono::TimeZone>(
    text: &str,
    tokens: &[Token],
    typed: &[(Id, String)],
    until: Option<Id>,
    services: &Services,
    now: &chrono::DateTime<Z>,
) -> Filled {
    let mut filled = Filled::default();
    for (before, token) in parts(text, tokens) {
        filled.text.push_str(before);
        filled.label.push_str(before);
        let Some(token) = token else { continue };
        let name = format!("{{{}}}", token.name);
        match token.kind.timer(services, now) {
            Some(timer) if filled.timers.len() < MAX_TIMERS => {
                if until == Some(token.id) && token.kind.expires() {
                    filled.until = Some(filled.timers.len() as u8);
                }
                filled.timers.push(timer);
                filled.text.push(MARK);
                filled.label.push_str(&name);
            }
            Some(_) => {
                filled.text.push_str(&name);
                filled.label.push_str(&name);
            }
            None => {
                let typed = typed.iter().find(|(id, _)| *id == token.id);
                let typed = typed.map_or(name, |(_, text)| text.clone());
                filled.text.push_str(&typed);
                filled.label.push_str(&typed);
            }
        }
    }
    filled
}

/// `text` as it would read now, a blank by its name.
pub fn example(text: &str, tokens: &[Token], services: &Services) -> String {
    let filled = fill(text, tokens, &[], None, services, &chrono::Local::now());
    let message = Message {
        timers: filled.timers,
        ..Message::simple(0, filled.text, [0; 3])
    };
    message.read(Now::local(), Duration::ZERO).text
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn token(id: u8, name: &str, kind: Kind) -> Token {
        let id = Id([id; 16]);
        let name = name.into();
        Token { id, name, kind }
    }

    fn period(seconds: u32, overrun: bool) -> Kind {
        Kind::Period {
            seconds,
            format: Format::MinutesSeconds,
            overrun,
        }
    }

    #[test]
    fn a_message_is_filled_with_typed_texts_and_timers() {
        let now = chrono::Utc.with_ymd_and_hms(2026, 12, 27, 9, 0, 0).unwrap();
        let tokens = [
            token(1, "Plate", Kind::Text),
            token(2, "Clock", Kind::Clock("HH:NN".into())),
            token(3, "Start", period(300, false)),
        ];
        let text = "{Clock}: {plate} {Nobody} {{Start} {Clock";
        let typed = [(tokens[0].id, "B 1234 {Clock}".to_owned())];
        let none = Services::default();
        let filled = fill(text, &tokens, &typed, Some(tokens[2].id), &none, &now);
        // What was typed is not looked at for tokens again.
        assert_eq!(
            filled.text,
            "\u{FFFC}: B 1234 {Clock} {Nobody} {\u{FFFC} {Clock"
        );
        assert_eq!(
            filled.label,
            "{Clock}: B 1234 {Clock} {Nobody} {{Start} {Clock"
        );
        assert_eq!(filled.timers.len(), 2);
        assert_eq!(filled.timers[0], Timer::Clock("HH:NN".into()));
        assert_eq!(filled.until, Some(1));
        let names: Vec<_> = used(text, &tokens).iter().map(|t| &*t.name).collect();
        assert_eq!(names, ["Clock", "Plate", "Start"]);
        // Only a countdown that ends can end the message.
        let overrun = [token(3, "Start", period(300, true))];
        let filled = fill("{Start}", &overrun, &[], Some(overrun[0].id), &none, &now);
        assert_eq!((filled.timers.len(), filled.until), (1, None));
        // Without services a countdown to one stays its name.
        let service = [token(
            4,
            "Sunday",
            Kind::Service {
                part: Part::Start,
                format: Format::HoursMinutes,
                overrun: false,
            },
        )];
        let text = "In {sunday}";
        let filled = fill(text, &service, &[], None, &none, &now);
        assert_eq!(
            (filled.text.as_str(), filled.timers.len()),
            ("In {Sunday}", 0)
        );
        let some = Services {
            list: vec![crate::services::Service {
                day: chrono::Weekday::Sun,
                start: 36_000,
                stop: 43_200,
            }],
            ..Services::default()
        };
        let filled = fill(text, &service, &[], Some(service[0].id), &some, &now);
        assert_eq!((filled.timers.len(), filled.until), (1, Some(0)));
    }

    #[test]
    fn timers_past_the_limit_stay_names() {
        let now = chrono::Utc.with_ymd_and_hms(2026, 12, 27, 9, 0, 0).unwrap();
        let tokens = [token(1, "C", Kind::Clock("hh".into()))];
        let text = "{C}".repeat(MAX_TIMERS + 1);
        let filled = fill(&text, &tokens, &[], None, &Services::default(), &now);
        assert_eq!(filled.timers.len(), MAX_TIMERS);
        assert!(filled.text.ends_with("\u{FFFC}{C}"));
    }

    #[test]
    fn a_new_name_reaches_the_text_and_leaves_the_rest() {
        let old = token(1, "Start", Kind::Text);
        assert_eq!(
            renamed("{start} at {Start}, {Other} Start", &old, "Begin"),
            "{Begin} at {Begin}, {Other} Start"
        );
        assert!(is_name("Begin at 7") && !is_name("a}b") && !is_name(" a") && !is_name(""));
    }
}
