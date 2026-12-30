//! A time, a day or both, as people and programs write them.

use std::fmt;

/// What a text names of it. At least one of the two is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    /// Year, month and day.
    pub day: Option<[u32; 3]>,
    /// Hours and minutes, from 0:00 to 23:59.
    pub time: Option<(u32, u32)>,
}

impl Moment {
    /// "14:00", "2027-01-15", "Jan 15, 2027 at 2 pm". Nothing if the text says anything else as well, or if it is not certain
    /// which day it means.
    pub fn read(text: &str) -> Option<Moment> {
        let text = text.trim();
        let alone = Moment {
            day: day(text),
            time: clock(text),
        };
        if alone.day.is_some() || alone.time.is_some() {
            return Some(alone);
        }
        let mut places = text.match_indices([' ', 'T', '\u{a0}', '\u{202f}']);
        places.find_map(|(at, between)| {
            let first = text[..at].trim_end_matches([',', ' ']);
            let first = first.strip_suffix(" at").unwrap_or(first);
            Some(Moment {
                day: Some(day(first.trim_end_matches(','))?),
                time: Some(clock(&text[at + between.len()..])?),
            })
        })
    }

    /// Whether everything that the other one names is the same in this one.
    pub fn has(&self, other: &Moment) -> bool {
        (other.day.is_none() || self.day == other.day)
            && (other.time.is_none() || self.time == other.time)
    }

    /// What the other one names, and the rest from this one.
    pub fn with(&self, other: &Moment) -> Moment {
        Moment {
            day: other.day.or(self.day),
            time: other.time.or(self.time),
        }
    }
}

/// "2027-01-15 14:00", or the part that is there.
impl fmt::Display for Moment {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        if let Some([year, month, day]) = self.day {
            write!(to, "{year:04}-{month:02}-{day:02}")?;
        }
        if self.day.is_some() && self.time.is_some() {
            to.write_str(" ")?;
        }
        match self.time {
            Some((hour, minute)) => write!(to, "{hour:02}:{minute:02}"),
            None => Ok(()),
        }
    }
}

/// "9:30", "2pm" and "14:00" as hours and minutes.
fn clock(text: &str) -> Option<(u32, u32)> {
    let text: String = text.to_lowercase().split_whitespace().collect();
    let half = [("a.m.", 0), ("am", 0), ("p.m.", 12), ("pm", 12)];
    let half = half
        .into_iter()
        .find_map(|(end, hours)| Some((text.strip_suffix(end)?, hours)));
    let (time, later) = half.map_or((&text[..], None), |(time, hours)| (time, Some(hours)));
    let (hour, minute) = match time.split_once(':') {
        Some((hour, minute)) => (number(hour, 2)?, number(minute, 2)?),
        None => (later.and_then(|_| number(time, 2))?, 0),
    };
    let hour = match later {
        Some(hours) => (1..=12).contains(&hour).then_some(hour % 12 + hours)?,
        None => hour,
    };
    (hour < 24 && minute < 60).then_some((hour, minute))
}

fn number(text: &str, longest: usize) -> Option<u32> {
    let is_number = text.bytes().all(|it| it.is_ascii_digit());
    (is_number && (1..=longest).contains(&text.len())).then(|| text.parse().ok())?
}

/// "3/5/2027" and "03.05.27". Nobody knows which one is the month, but they stand in the same places.
pub(crate) fn parts_of_a_day(text: &str) -> Option<[u32; 3]> {
    let text = text.trim();
    let between = text.chars().find(|it| !it.is_ascii_digit())?;
    if !['/', '-', '.'].contains(&between) {
        return None;
    }
    let parts: Vec<_> = text.split(between).collect();
    let [first, second, third] = parts[..] else {
        return None;
    };
    match first.len() {
        4 => Some([year(first)?, number(second, 2)?, number(third, 2)?]),
        _ => Some([number(first, 2)?, number(second, 2)?, year(third)?]),
    }
}

/// Month and day in "5 Jan" and "Mon, January 5", where the year is missing.
pub(crate) fn day_without_year(text: &str) -> Option<[u32; 2]> {
    let (month, numbers) = month_and_numbers(&text.to_lowercase());
    let [day] = &numbers[..] else {
        return None;
    };
    let day = number(day, 2).filter(|day| (1..=31).contains(day))?;
    Some([month?, day])
}

/// Whether a text such as "3/5/2027" can be this day, whatever stands first in it.
pub(crate) fn can_be_the_day(text: &str, [year, month, day]: [u32; 3]) -> bool {
    parts_of_a_day(text).is_some_and(|parts| match parts {
        [first, second, third] if first > 31 => {
            first == year && [[second, third], [third, second]].contains(&[month, day])
        }
        [first, second, last] => {
            last == year && [[first, second], [second, first]].contains(&[month, day])
        }
    })
}

/// "95" is in the last century, and "27" is not.
fn year(text: &str) -> Option<u32> {
    match (text.len(), number(text, 4)?) {
        (4, year) => Some(year),
        (2, year) => Some(if year < 50 { 2000 } else { 1900 } + year),
        _ => None,
    }
}

/// Year, month and day, if that is certain: "2027-03-12", "25/03/2027", "Fri, March 12, 2027".
fn day(text: &str) -> Option<[u32; 3]> {
    if let Some(parts) = parts_of_a_day(text) {
        let [year, month, day] = match parts {
            [year, month, day] if year > 31 => [year, month, day],
            [day, month, year] if day > 12 || day == month => [year, month, day],
            [month, day, year] if day > 12 => [year, month, day],
            _ => return None,
        };
        return is_a_day(year, month, day);
    }
    let (month, numbers) = month_and_numbers(&text.to_lowercase());
    let (day, of) = match &numbers[..] {
        [first, second] if first.len() == 4 => (second, first),
        [first, second] => (first, second),
        _ => return None,
    };
    is_a_day(year(of)?, month?, number(day, 2)?)
}

/// The month by its name, and every other word that is no day of the week.
fn month_and_numbers(text: &str) -> (Option<u32>, Vec<String>) {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    const DAYS: [&str; 7] = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let is_short = |word: &str, names: &[&str]| {
        let mut names = names.iter();
        names.position(|name| word.len() >= 3 && name.starts_with(word))
    };
    let words = text.split([' ', ',', '.', '-', '/', '\u{a0}']);
    let (mut month, mut numbers) = (None, Vec::new());
    for word in words.filter(|it| !it.is_empty()) {
        match is_short(word, &MONTHS) {
            Some(at) if month.is_none() => month = Some(at as u32 + 1),
            _ if is_short(word, &DAYS).is_some() => {}
            _ => numbers.push(word.to_owned()),
        }
    }
    (month, numbers)
}

fn is_a_day(year: u32, month: u32, day: u32) -> Option<[u32; 3]> {
    let is_one = (1..=12).contains(&month) && (1..=31).contains(&day);
    is_one.then_some([year, month, day])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_with_a_time_is_read_and_written_in_one_way() {
        for (text, same) in [
            ("14:00", "14:00"),
            ("2 pm", "14:00"),
            ("2027-01-15", "2027-01-15"),
            ("2027-01-15T14:00", "2027-01-15 14:00"),
            ("2027-01-15 2:30 PM", "2027-01-15 14:30"),
            ("Jan 15, 2027 at 9:05", "2027-01-15 09:05"),
            ("15 January 2027, 9:05 am", "2027-01-15 09:05"),
            ("Fri, 15 Jan 2027 at 2\u{202f}PM", "2027-01-15 14:00"),
        ] {
            let read = Moment::read(text).map(|it| it.to_string());
            assert_eq!(read.as_deref(), Some(same), "{text}");
        }
        for text in [
            "",
            "14",
            "24:00",
            "9:60",
            "at 14:00",
            "tomorrow",
            "03/04/2027 14:00",
            "2027-01-15 14:00 to 15:00",
        ] {
            assert_eq!(Moment::read(text), None, "{text}");
        }
    }

    #[test]
    fn what_is_not_named_stays() {
        let of = |text| Moment::read(text).unwrap();
        let whole = of("2027-01-15 14:00");
        for (part, both) in [
            ("9:30", "2027-01-15 09:30"),
            ("2027-02-03", "2027-02-03 14:00"),
            ("2027-02-03 9:30", "2027-02-03 09:30"),
        ] {
            assert_eq!(whole.with(&of(part)), of(both));
            assert!(of(both).has(&of(part)));
            assert!(!whole.has(&of(part)));
        }
        assert!(!of("14:00").has(&whole), "the day is missing");
    }
}
