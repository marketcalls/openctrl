//! A time in words, such as "7m 31s", "8 minutes" or "2 minutes ago".

use super::{HOUR, SLACK};

const MINUTE: f64 = 60.0;
const DAY: f64 = 24.0 * HOUR;

const UNITS: [(&str, f64); 18] = [
    ("seconds", 1.0),
    ("second", 1.0),
    ("secs", 1.0),
    ("sec", 1.0),
    ("s", 1.0),
    ("minutes", MINUTE),
    ("minute", MINUTE),
    ("mins", MINUTE),
    ("min", MINUTE),
    ("m", MINUTE),
    ("hours", HOUR),
    ("hour", HOUR),
    ("hrs", HOUR),
    ("hr", HOUR),
    ("h", HOUR),
    ("days", DAY),
    ("day", DAY),
    ("d", DAY),
];

/// How many seconds ago, and how exact that is.
const AGO: [(&str, f64, f64); 7] = [
    ("just now", 0.0, MINUTE),
    ("a moment ago", 0.0, MINUTE),
    ("a few moments ago", 0.0, MINUTE),
    ("a few seconds ago", 0.0, MINUTE),
    ("less than a minute ago", 0.0, MINUTE),
    ("a minute ago", MINUTE, MINUTE),
    ("an hour ago", HOUR, HOUR),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Span {
    seconds: f64,
    /// The smallest step that it shows.
    step: f64,
    ago: bool,
}

impl Span {
    /// One that did not change is no clock, and stays what it was.
    pub(super) fn follows(&self, then: &Span, passed: f64) -> bool {
        // Each shows only what is full, so there can be nearly one more step behind it.
        let fits = |change: f64, less: f64, more: f64| {
            change >= 0.0 && (change - less - SLACK..=change + more + SLACK).contains(&passed)
        };
        let went = self.seconds - then.seconds;
        // Whoever pays by the time decides on "8 minutes" and "2 hours". Only what is over, or shows seconds, goes up.
        let may_go_up = self.ago || (self.step < MINUTE && then.step < MINUTE);
        let may_go_down = !self.ago && self.step <= MINUTE;
        self == then
            || self.ago == then.ago
                && (may_go_up && fits(went, then.step, self.step)
                    || may_go_down && fits(-went, self.step, then.step))
    }
}

/// The time that this begins with, and its length.
pub(super) fn span(text: &str) -> Option<(Span, usize)> {
    let known = AGO.iter().find_map(|&(words, seconds, step)| {
        let ago = true;
        let end = begins_with(text, words)?;
        Some((Span { seconds, step, ago }, end))
    });
    known.or_else(|| counted(text))
}

/// Whether a text that goes on like this only names the unit of the number before it: "07:31s".
pub(super) fn begins_with_unit(text: &str) -> bool {
    let letters = letters(text);
    unit(&text[..letters]).is_some() && !text[letters..].starts_with(char::is_alphanumeric)
}

struct Part {
    number: f64,
    unit: f64,
    /// "5 m" is a length, and "Phone 6s" a name.
    is_clear: bool,
    length: usize,
}

fn counted(text: &str) -> Option<(Span, usize)> {
    let mut parts = vec![part(text)?];
    let mut end = parts[0].length;
    while let Some((gap, next)) = next_part(&text[end..])
        && next.unit < parts[parts.len() - 1].unit
    {
        end += gap + next.length;
        parts.push(next);
    }
    let is_clear = parts.len() > 1 || parts[0].is_clear;
    if !is_clear || text[end..].starts_with(char::is_alphanumeric) {
        return None;
    }
    let ago = begins_with(&text[end..], " ago");
    let span = Span {
        seconds: parts.iter().map(|part| part.number * part.unit).sum(),
        step: parts[parts.len() - 1].unit,
        ago: ago.is_some(),
    };
    Some((span, end + ago.unwrap_or(0)))
}

/// The number and its unit after what stands between two of them.
fn next_part(text: &str) -> Option<(usize, Part)> {
    let between = [" and ", ", ", " ", ""];
    let mut found = between.iter().filter(|gap| text.starts_with(**gap));
    found.find_map(|gap| Some((gap.len(), part(&text[gap.len()..])?)))
}

fn part(text: &str) -> Option<Part> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let rest = &text[digits..];
    let name = rest.trim_start_matches([' ', '\u{a0}']);
    let letters = letters(name);
    let unit = unit(&name[..letters])?;
    (1..=4).contains(&digits).then_some(Part {
        number: text[..digits].parse().ok()?,
        unit,
        is_clear: letters > 1 || (unit < MINUTE && digits > 1),
        length: digits + (rest.len() - name.len()) + letters,
    })
}

fn letters(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_alphabetic).count()
}

fn unit(word: &str) -> Option<f64> {
    let mut units = UNITS.iter();
    units.find_map(|(name, unit)| name.eq_ignore_ascii_case(word).then_some(*unit))
}

fn begins_with(text: &str, words: &str) -> Option<usize> {
    let (start, rest) = text.split_at_checked(words.len())?;
    let is_whole = !rest.starts_with(char::is_alphanumeric);
    (start.eq_ignore_ascii_case(words) && is_whole).then_some(words.len())
}
