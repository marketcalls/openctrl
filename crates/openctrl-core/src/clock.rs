//! Whether a text differs from what it was only because a clock in it went on.
//!
//! A window with a clock would otherwise void every approval that a person takes a moment for. But a text is all that the
//! safety rules and the person have, so a change counts as a clock only if it looks like one and went on by just as much as
//! time has passed. A number alone never does: it could be an amount.

mod span;

use span::{Span, begins_with_unit, span};
use std::time::Duration;

/// What is read is up to so much older or newer than the moment that was noted for it.
const SLACK: f64 = 2.0;
const HOUR: f64 = 3600.0;

/// `passed` is the time between the two. The same text counts too.
pub fn is_the_same_but_for_clocks(then: &str, now: &str, passed: Duration) -> bool {
    if then == now {
        return true;
    }
    let (then, now) = (parts(then), parts(now));
    let went_on = |(then, now): (&Part, &Part)| match (then, now) {
        (Part::Time(then), Part::Time(now)) => now.follows(then, passed.as_secs_f64()),
        (Part::Span(then), Part::Span(now)) => now.follows(then, passed.as_secs_f64()),
        (then, now) => then == now,
    };
    then.len() == now.len() && then.iter().zip(&now).all(went_on)
}

#[derive(Debug, PartialEq)]
enum Part<'a> {
    Text(&'a str),
    Time(Time),
    Span(Span),
}

/// The longest clock that these texts begin with, and of how many of them it is made. Many pages write each number of a
/// countdown, and each ":" between them, as a text of its own.
pub fn clock_in_pieces(texts: &[&str]) -> Option<(String, usize)> {
    const MOST: usize = 8;
    let is_piece = |text: &&str| {
        let is_number = (1..=2).contains(&text.len()) && text.bytes().all(|it| it.is_ascii_digit());
        is_number || *text == ":" || text.bytes().all(|it| it.is_ascii_alphabetic())
    };
    let pieces = texts.iter().map(|text| text.trim());
    let pieces: Vec<_> = pieces.take(MOST).take_while(is_piece).collect();
    let mut counts = (2..=pieces.len()).rev();
    counts.find_map(|count| {
        let whole = pieces[..count].join(" ").replace(" : ", ":");
        is_only_a_clock(&whole).then_some((whole, count))
    })
}

/// Whether there is nothing else in it than one clock.
fn is_only_a_clock(text: &str) -> bool {
    matches!(
        parts(text)[..],
        [
            Part::Text(""),
            Part::Time(_) | Part::Span(_),
            Part::Text("")
        ]
    )
}

/// Such as `10:45`, `1:02:03`, `0:07.35` or `9:30 PM`.
#[derive(Debug, PartialEq)]
struct Time {
    /// Two or three of them.
    numbers: Vec<u32>,
    fraction: Option<String>,
    /// Whether it says that it is before or after noon.
    after_noon: Option<bool>,
}

impl Time {
    fn follows(&self, then: &Time, passed: f64) -> bool {
        let digits = |it: &Time| it.fraction.as_ref().map(String::len);
        let same_form = self.numbers.len() == then.numbers.len()
            && digits(self) == digits(then)
            && self.after_noon.is_some() == then.after_noon.is_some();
        same_form && (self.follows_as(then, passed, true) || self.follows_as(then, passed, false))
    }

    /// `10:45` can be hours and minutes or minutes and seconds.
    fn follows_as(&self, then: &Time, passed: f64, with_hours: bool) -> bool {
        let (Some(from), Some(to)) = (then.seconds(with_hours), self.seconds(with_hours)) else {
            return false;
        };
        let hour = |it: &Time| it.numbers[0];
        let round = match (then.after_noon, hour(then), hour(self)) {
            _ if !with_hours => 0.0,
            (Some(true), ..) if to < from => 24.0 * HOUR,
            (None, 23, 0) => 24.0 * HOUR,
            (None, 12, 1) => 12.0 * HOUR,
            _ => 0.0,
        };
        // The smallest step that it shows. A clock can take its next one at any moment.
        let step = match (self.numbers.len(), with_hours) {
            (2, true) => 60.0,
            _ => 1.0,
        };
        // One that counts down goes the other way.
        let went = [to + round - from, from - to];
        went.iter().any(|it| (it - passed).abs() <= step + SLACK)
    }

    /// Nothing if it cannot be this kind of time.
    fn seconds(&self, with_hours: bool) -> Option<f64> {
        let of = |it: usize| self.numbers.get(it).copied().map(f64::from);
        let fraction = self.fraction.as_deref().unwrap_or("0");
        let fraction: f64 = format!("0.{fraction}").parse().ok()?;
        if !with_hours {
            let has_two = self.numbers.len() == 2 && self.after_noon.is_none();
            return has_two.then_some(of(0)? * 60.0 + of(1)? + fraction);
        }
        if self.numbers.len() == 2 && self.fraction.is_some() {
            return None;
        }
        let hours = match (self.after_noon, self.numbers[0]) {
            (Some(_), 0 | 13..) => return None,
            (Some(after_noon), hours) => hours % 12 + if after_noon { 12 } else { 0 },
            (None, hours) => hours,
        };
        Some(f64::from(hours) * HOUR + of(1)? * 60.0 + of(2).unwrap_or(0.0) + fraction)
    }
}

fn parts(text: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let (mut from, mut at) = (0, 0);
    while let Some(letter) = text[at..].chars().next() {
        let begins = text[..at].chars().next_back().is_none_or(may_stand_before);
        let found = begins.then(|| clock(&text[at..])).flatten();
        if let Some((clock, length)) = found {
            parts.push(Part::Text(&text[from..at]));
            parts.push(clock);
            at += length;
            from = at;
        } else {
            at += letter.len_utf8();
        }
    }
    parts.push(Part::Text(&text[from..]));
    parts
}

/// The clock that this begins with, and its length.
fn clock(text: &str) -> Option<(Part<'static>, usize)> {
    let time = time(text).map(|(time, length)| (Part::Time(time), length));
    time.or_else(|| span(text).map(|(span, length)| (Part::Span(span), length)))
}

/// Not a piece of a longer number, of a name or of an amount.
fn may_stand_before(letter: char) -> bool {
    letter.is_whitespace()
        || matches!(
            letter,
            '(' | '[' | '-' | '\u{2212}' | '\u{b7}' | '\u{2022}' | '|'
        )
}

/// The time that this begins with, and its length.
fn time(text: &str) -> Option<(Time, usize)> {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let first = digits(text);
    if !(1..=2).contains(&first) {
        return None;
    }
    let mut numbers = vec![text[..first].parse().ok()?];
    let mut end = first;
    while let Some(rest) = text[end..].strip_prefix(':') {
        let number: u32 = rest.get(..2).filter(|it| digits(it) == 2)?.parse().ok()?;
        if number > 59 || numbers.len() == 3 {
            return None;
        }
        numbers.push(number);
        end += 3;
    }
    let mut fraction = None;
    if let Some(rest) = text[end..].strip_prefix(['.', ',']) {
        let count = digits(rest);
        if (1..=3).contains(&count) {
            fraction = Some(rest[..count].to_string());
            end += 1 + count;
        }
    }
    let mut after_noon = None;
    let rest = text[end..].trim_start();
    if let Some((half, after)) = rest.split_at_checked(2)
        && let half @ ("am" | "pm") = half.to_lowercase().as_str()
        && !after.starts_with(char::is_alphanumeric)
    {
        after_noon = Some(half == "pm");
        end = text.len() - after.len();
    }
    let ends_here = match text[end..].strip_prefix(['.', ',']) {
        // The end of a sentence. Otherwise this is a longer number or the name of a file.
        Some(rest) => !rest.starts_with(char::is_alphanumeric),
        None => {
            let goes_on = |it: char| it.is_alphanumeric() || matches!(it, ':' | '%' | '_');
            !text[end..].starts_with(goes_on) || begins_with_unit(&text[end..])
        }
    };
    let time = Time {
        numbers,
        fraction,
        after_noon,
    };
    (time.numbers.len() > 1 && ends_here).then_some((time, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn went_on(then: &str, now: &str, seconds: f64) -> bool {
        is_the_same_but_for_clocks(then, now, Duration::from_secs_f64(seconds))
    }

    #[test]
    fn the_longest_clock_in_pieces_counts() {
        let clock = |texts: &[&str]| clock_in_pieces(texts);
        let whole = clock(&["1", ":", "07", ":", "31", "left", "in", "stock"]);
        assert_eq!(whole, Some(("1:07:31".into(), 5)));
        assert_eq!(clock(&["12", "17"]), None);
        assert_eq!(clock(&["12", "of", "17"]), None);
        assert_eq!(clock(&["10:45"]), None, "it needs no help");
    }

    #[test]
    fn a_clock_may_go_on_by_as_much_as_time_has_passed() {
        for (then, now, seconds) in [
            ("10:45", "10:46", 5.0),
            ("10:45", "10:55", 600.0),
            ("Monday 10:59", "Monday 11:00", 30.0),
            ("10:45:07", "10:45:12", 5.0),
            ("0:07.35", "0:09.10", 1.75),
            ("Call with Sam 1:59", "Call with Sam 2:04", 5.0),
            ("23:59", "0:00", 20.0),
            ("12:59", "1:00", 20.0),
            ("11:59 AM", "12:00 PM", 20.0),
            ("11:59pm", "12:00am", 20.0),
            // Also one that counts down.
            (
                "Your place is kept for 4:59",
                "Your place is kept for 4:49",
                10.0,
            ),
            ("1:02 / 3:45", "1:05 / 3:45", 3.0),
            ("10:45 among friends", "10:46 among friends", 5.0),
            ("Nothing new", "Nothing new", 0.0),
        ] {
            assert!(went_on(then, now, seconds), "{then} {now}");
        }
    }

    #[test]
    fn a_time_that_did_something_else_is_no_clock() {
        for (then, now, seconds) in [
            ("Meeting at 10:45", "Meeting at 11:45", 5.0),
            ("Meeting at 10:45", "Meeting at 10:15", 5.0),
            ("9:30 AM", "9:30 PM", 5.0),
            ("1:00 PM", "1:00 AM", 5.0),
            ("13:00", "1:00", 5.0),
            ("0:07", "0:27", 5.0),
            ("10:45:07", "10:45:07.5", 1.0),
            ("10:45", "10:45:01", 1.0),
            ("10:45", "10:45 PM", 1.0),
        ] {
            assert!(!went_on(then, now, seconds), "{then} {now}");
        }
    }

    #[test]
    fn nothing_that_a_person_has_to_know_passes_for_a_clock() {
        for (then, now) in [
            ("7", "8"),
            ("Pay 10.45", "Pay 10.46"),
            ("$10:45", "$10:46"),
            ("1,10:45", "1,10:46"),
            ("Delete 3 files?", "Delete 4 files?"),
            ("To Sam 10:45", "To Kim 10:46"),
            ("Card 11:22:33:44", "Card 11:22:33:45"),
            ("talk 10:45.mp4", "talk 10:46.mp4"),
            ("Room10:45", "Room10:46"),
            ("10:75", "10:76"),
            ("110:45", "110:46"),
            ("10:45", "Send"),
            ("10:45", ""),
            ("10:45 \u{20ac}5", "10:46 \u{20ac}6"),
        ] {
            assert!(!went_on(then, now, 1.0), "{then} {now}");
        }
    }

    #[test]
    fn a_time_in_words_goes_on_like_a_clock() {
        for (then, now, seconds) in [
            (
                "Your seats are held for 7m 31s",
                "Your seats are held for 7m 28s",
                3.0,
            ),
            ("Held for 7m 1s.", "Held for 6m 56s.", 5.0),
            ("Held for 1h5m30s", "Held for 1h5m20s", 10.0),
            ("Time left 07:31s", "Time left 07:28s", 3.0),
            (
                "Offer ends in 451 seconds",
                "Offer ends in 446 seconds",
                5.0,
            ),
            ("Send again in 31s", "Send again in 27s", 4.0),
            (
                "Session expires in 8 minutes",
                "Session expires in 7 minutes",
                5.0,
            ),
            (
                "Ends in 1 hour and 5 minutes",
                "Ends in 1 hour and 4 minutes",
                5.0,
            ),
            ("Ends in 1 hour", "Ends in 59 minutes", 5.0),
            ("1 minute left", "55 seconds left", 5.0),
            (
                "02 Days 07 Hrs 31 Min 02 Sec",
                "02 Days 07 Hrs 30 Min 58 Sec",
                4.0,
            ),
            ("Sam, 2 minutes ago", "Sam, 3 minutes ago", 5.0),
            ("Edited 59 minutes ago", "Edited 1 hour ago", 5.0),
            ("Draft saved just now", "Draft saved 1 minute ago", 20.0),
            ("Saved a few seconds ago", "Saved a minute ago", 20.0),
            (
                "Held for 7:31, at most 20 minutes",
                "Held for 7:01, at most 20 minutes",
                30.0,
            ),
            (
                "Rounds of 90 seconds, 7:31 left",
                "Rounds of 90 seconds, 7:01 left",
                30.0,
            ),
        ] {
            assert!(went_on(then, now, seconds), "{then} {now}");
        }
        for (then, now, seconds) in [
            ("Held for 7m 31s", "Held for 7m 11s", 3.0),
            ("Held for 7m 31s", "Held for 2m 31s", 3.0),
            ("Ends in 8 minutes", "Ends in 6 minutes", 5.0),
            ("Ends in 1 hour", "Ends in 5 minutes", 5.0),
            ("2 minutes ago", "3 minutes left", 5.0),
            ("5 minutes ago", "2 minutes ago", 5.0),
            ("just now", "5 minutes ago", 20.0),
            // Whoever pays by the time has to know how long it is.
            ("Rent it for 8 minutes", "Rent it for 9 minutes", 5.0),
            ("Rent it for 2 hours", "Rent it for 3 hours", 5.0),
            ("Rent it for 3 hours", "Rent it for 2 hours", 5.0),
            ("Rent it for 2 days", "Rent it for 3 days", 5.0),
            ("5 m of cable", "4 m of cable", 5.0),
            ("Sell 5M", "Sell 4M", 1.0),
            ("Phone 6s", "Phone 5s", 1.0),
            ("$31 seconds", "$30 seconds", 1.0),
            ("1,451 seconds", "1,450 seconds", 1.0),
            ("31 seats", "30 seats", 1.0),
            ("31 seconds, 5 seats", "30 seconds, 6 seats", 1.0),
        ] {
            assert!(!went_on(then, now, seconds), "{then} {now}");
        }
    }

    #[test]
    fn a_text_in_any_letters_is_read_without_harm() {
        for text in [
            "",
            ":",
            "1:",
            "é10:45é",
            "10:4é",
            "1:23.é",
            "12:34 é",
            "\u{1f551}10:45",
            "7m 3é",
            "7 é",
            "7m\u{a0}31é",
            "a é",
            "10:45é",
        ] {
            assert!(went_on(text, text, 0.0));
            assert!(!went_on(text, "10:45 or so", 0.0));
        }
    }
}
