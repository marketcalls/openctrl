//! Days as people name them when they look for something from the past: "yesterday", "last week", "on Monday", "in March".
//!
//! Nothing here asks for the time. Whoever searches says what the clock of the person shows, so a test can make up any day.

use super::said::{number, ordinal};

/// Year, month, day, hour, minute, second, as the clock of the person shows it.
pub type Time = [i32; 6];

/// A stretch of the past. What it means depends on today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct When {
    pub stretch: Stretch,
    /// "Since Monday" goes on until now.
    pub since: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stretch {
    /// `count` days from so many days ago on. Yesterday is one day, one day ago.
    Days {
        ago: u32,
        count: u32,
    },
    /// A part of a day, from one hour to another. The night ends after 24.
    Hours {
        ago: u32,
        from: u8,
        to: u8,
    },
    /// The last one before today. Monday is 0.
    Weekday(u8),
    /// 0 is this one. A week begins on Monday.
    Week(u32),
    Month(u32),
    Year(u32),
    /// From 1. Without a year it is the last one that has begun.
    Named {
        month: u8,
        year: Option<i32>,
    },
    Date {
        day: u8,
        month: u8,
        year: Option<i32>,
    },
    In(i32),
}

pub(super) const UNIT_DAYS: [(&str, u32); 4] =
    [("day", 1), ("week", 7), ("month", 30), ("year", 365)];
pub(super) const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];
pub(super) const MONTHS: [&str; 12] = [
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
/// Nobody has pictures from before that, and a smaller number means something else.
const YEARS: std::ops::RangeInclusive<u32> = 1970..=2199;
/// What is counted back from today is never more than this.
const LONGEST: u32 = 36_500;

impl When {
    /// From the first moment on, and up to the second one without it.
    pub fn span(&self, now: Time) -> (Time, Time) {
        let today = Day::of(now);
        let (from, to) = self.stretch.days(today);
        let hours = match self.stretch {
            Stretch::Hours { from, to, .. } => (from, to),
            _ => (0, 0),
        };
        let until = match self.since {
            true => today.plus(1).at(0),
            false => to.at(hours.1),
        };
        (from.at(hours.0), until)
    }

    /// The one that these words begin with, and how many of them belong to it.
    pub(super) fn read(words: &[&str]) -> Option<(When, usize)> {
        let (since, before) = match words {
            ["since", ..] => (true, 1),
            ["on" | "in" | "from" | "of" | "during" | "at", ..] => (false, 1),
            _ => (false, 0),
        };
        let article = usize::from(words.get(before) == Some(&"the"));
        let start = before + article;
        let (stretch, length) = stretch(&words[start..], before > 0)?;
        Some((When { stretch, since }, start + length))
    }
}

/// `is_certain` stands for a word such as "in" before it. Alone, "May" and "2026" can mean anything.
fn stretch(words: &[&str], is_certain: bool) -> Option<(Stretch, usize)> {
    let days = |ago, count| Stretch::Days { ago, count };
    let hours = |ago, from, to| Stretch::Hours { ago, from, to };
    Some(match words {
        ["day", "before", "yesterday", ..] => (days(2, 1), 3),
        ["yesterday", part, ..] if part_of_day(part).is_some() => {
            let (from, to) = part_of_day(part)?;
            (hours(1, from, to), 2)
        }
        ["today", ..] => (days(0, 1), 1),
        ["yesterday", ..] => (days(1, 1), 1),
        ["last", "night", ..] => (hours(1, 18, 30), 2),
        ["this", part, ..] if part_of_day(part).is_some() => {
            let (from, to) = part_of_day(part)?;
            (hours(0, from, to), 2)
        }
        ["this" | "current", "week", ..] => (Stretch::Week(0), 2),
        ["this" | "current", "month", ..] => (Stretch::Month(0), 2),
        ["this" | "current", "year", ..] => (Stretch::Year(0), 2),
        ["last" | "previous" | "past", "week", ..] => (Stretch::Week(1), 2),
        ["last" | "previous" | "past", "month", ..] => (Stretch::Month(1), 2),
        ["last" | "previous" | "past", "year", ..] => (Stretch::Year(1), 2),
        ["last" | "past" | "this", day, ..] if weekday(day).is_some() => {
            (Stretch::Weekday(weekday(day)?), 2)
        }
        ["last" | "past", name, ..] if month(name).is_some() => {
            let month = month(name)?;
            (Stretch::Named { month, year: None }, 2)
        }
        ["last" | "past", count, unit, ..] => {
            let all = number(count)?.checked_mul(unit_days(unit)?)?;
            let all = Some(all).filter(|all| (1..=LONGEST).contains(all))?;
            (days(all - 1, all), 3)
        }
        [count, unit, "ago", ..] => {
            let one = || ["a", "an"].contains(count).then_some(1);
            let ago = number(count).or_else(one)?.checked_mul(unit_days(unit)?)?;
            let length = unit_days(unit)?;
            let ago = Some(ago).filter(|ago| *ago <= LONGEST)?;
            // "A week ago" is not that one day exactly.
            (days(ago + around(length), around(length) * 2 + 1), 3)
        }
        [day, ..] if weekday(day).is_some() => (Stretch::Weekday(weekday(day)?), 1),
        _ => return date(words, is_certain),
    })
}

/// "March", "March 2026", "5 March", "March 5th", "the fifth of March 2026", "2026".
fn date(words: &[&str], is_certain: bool) -> Option<(Stretch, usize)> {
    let year = |at: usize| {
        let year = number(words.get(at)?)?;
        YEARS.contains(&year).then(|| i32::try_from(year).ok())?
    };
    let with_year = |day: Option<u32>, month: u8, length: usize| {
        let year = year(length);
        let length = length + usize::from(year.is_some());
        let stretch = match day {
            Some(day) => Stretch::Date {
                day: u8::try_from(day)
                    .ok()
                    .filter(|day| (1..=31).contains(day))?,
                month,
                year,
            },
            None => Stretch::Named { month, year },
        };
        Some((stretch, length))
    };
    if let Some(year) = year(0).filter(|_| is_certain) {
        return Some((Stretch::In(year), 1));
    }
    if let Some(month) = words.first().and_then(|it| month(it)) {
        if let Some((day, length)) = day_of_month(&words[1..]) {
            return with_year(Some(day), month, 1 + length);
        }
        let is_a_name = !["may", "march"].contains(&words[0]);
        let has_year = year(1).is_some();
        return with_year(None, month, 1).filter(|_| is_certain || is_a_name || has_year);
    }
    let (day, length) = day_of_month(words)?;
    let of = usize::from(words.get(length) == Some(&"of"));
    let month = month(words.get(length + of)?)?;
    with_year(Some(day), month, length + of + 1)
}

fn day_of_month(words: &[&str]) -> Option<(u32, usize)> {
    let (day, length) = ordinal(words).or_else(|| Some((number(words.first()?)?, 1)))?;
    (1..=31).contains(&day).then_some((day, length))
}

pub(super) fn part_of_day(word: &str) -> Option<(u8, u8)> {
    match word {
        "morning" => Some((0, 12)),
        "afternoon" => Some((12, 18)),
        "evening" | "night" => Some((17, 24)),
        _ => None,
    }
}

/// So many days before and after count, too, if somebody says that it was a week or a year ago.
pub(super) fn around(length: u32) -> u32 {
    length / 4
}

fn unit_days(word: &str) -> Option<u32> {
    let word = word.strip_suffix('s').unwrap_or(word);
    let unit = UNIT_DAYS.iter().find(|(name, _)| *name == word);
    unit.map(|(_, days)| *days)
}

fn weekday(word: &str) -> Option<u8> {
    place(&WEEKDAYS, word)
}

/// From 1.
fn month(word: &str) -> Option<u8> {
    place(&MONTHS, word).map(|it| it + 1)
}

fn place(names: &[&str], word: &str) -> Option<u8> {
    let place = names.iter().position(|name| *name == word)?;
    u8::try_from(place).ok()
}

impl Stretch {
    /// The first day, and the first one that does not belong to it any more.
    fn days(self, today: Day) -> (Day, Day) {
        let [year, month, _] = today.date();
        let of_month = |months: i32| {
            let all = year * 12 + month - 1 + months;
            Day::from(all.div_euclid(12), all.rem_euclid(12) + 1, 1)
        };
        let back = |it: u32| i32::try_from(it.min(LONGEST)).unwrap_or_default();
        match self {
            Stretch::Days { ago, count } => {
                let first = today.plus(-back(ago));
                (first, first.plus(back(count)))
            }
            Stretch::Hours { ago, .. } => (today.plus(-back(ago)), today.plus(-back(ago))),
            Stretch::Weekday(day) => {
                let ago = (today.weekday() - i32::from(day) + 6).rem_euclid(7) + 1;
                (today.plus(-ago), today.plus(1 - ago))
            }
            Stretch::Week(ago) => {
                let first = today.plus(-today.weekday() - 7 * back(ago));
                (first, first.plus(7))
            }
            Stretch::Month(ago) => (of_month(-back(ago)), of_month(1 - back(ago))),
            Stretch::Year(ago) => whole_year(year - back(ago)),
            Stretch::In(year) => whole_year(year),
            Stretch::Named { month: name, year } => {
                let name = i32::from(name);
                let months = match year {
                    Some(year) => (year - today.date()[0]) * 12 + name - month,
                    None => -(month - name).rem_euclid(12),
                };
                (of_month(months), of_month(months + 1))
            }
            Stretch::Date {
                day,
                month,
                year: said,
            } => {
                let of = |year| Day::from(year, month.into(), day.into());
                let is_to_come = of(year) > today;
                let day = of(said.unwrap_or(year - i32::from(is_to_come)));
                (day, day.plus(1))
            }
        }
    }
}

fn whole_year(year: i32) -> (Day, Day) {
    (Day::from(year, 1, 1), Day::from(year + 1, 1, 1))
}

/// Counted from the first of January 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Day(i32);

const MONTH_DAYS: [i32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// How many days all years before this one have together, from the year 1 on.
fn before_year(year: i32) -> i32 {
    let years = year - 1;
    years * 365 + years.div_euclid(4) - years.div_euclid(100) + years.div_euclid(400)
}

impl Day {
    pub fn of([year, month, day, ..]: Time) -> Day {
        Day::from(year, month, day)
    }

    /// What no calendar has becomes the nearest day that it has: the clock of a computer and a file can hold anything.
    fn from(year: i32, month: i32, day: i32) -> Day {
        let (year, month) = (year.clamp(1, 9_999), month.clamp(1, 12));
        let months = MONTH_DAYS.iter().zip(1..).map(|(days, number)| {
            let is_longer = number == 2 && is_leap(year);
            (number, days + i32::from(is_longer))
        });
        let (mut before, mut longest) = (0, 31);
        for (number, days) in months {
            if number < month {
                before += days;
            } else if number == month {
                longest = days;
            }
        }
        Day(before_year(year) - before_year(1970) + before + day.clamp(1, longest) - 1)
    }

    /// Year, month and day.
    fn date(self) -> [i32; 3] {
        let all = self.0 + before_year(1970);
        let mut year = all.div_euclid(365) + 1;
        while before_year(year) > all {
            year -= 1;
        }
        let mut left = all - before_year(year);
        let mut month = 1;
        for (days, number) in MONTH_DAYS.iter().zip(1..) {
            let days = days + i32::from(number == 2 && is_leap(year));
            if left < days {
                month = number;
                break;
            }
            left -= days;
        }
        [year, month, left + 1]
    }

    pub fn plus(self, days: i32) -> Day {
        Day(self.0.saturating_add(days))
    }

    /// Monday is 0. The first of January 1970 was a Thursday.
    fn weekday(self) -> i32 {
        (self.0 + 3).rem_euclid(7)
    }

    /// The hours can go on after midnight.
    fn at(self, hour: u8) -> Time {
        let [year, month, day] = self.plus(i32::from(hour / 24)).date();
        [year, month, day, i32::from(hour % 24), 0, 0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Friday.
    const NOW: Time = [2027, 1, 1, 15, 30, 0];

    fn span(words: &str, now: Time) -> Option<(Time, Time)> {
        let words: Vec<_> = words.split(' ').collect();
        let (when, length) = When::read(&words)?;
        (length == words.len()).then(|| when.span(now))
    }

    fn day([year, month, day]: [i32; 3]) -> Time {
        [year, month, day, 0, 0, 0]
    }

    #[test]
    fn days_are_named_as_people_do() {
        for (words, from, to) in [
            ("today", [2027, 1, 1], [2027, 1, 2]),
            ("from yesterday", [2026, 12, 31], [2027, 1, 1]),
            ("the day before yesterday", [2026, 12, 30], [2026, 12, 31]),
            ("3 days ago", [2026, 12, 29], [2026, 12, 30]),
            ("three days ago", [2026, 12, 29], [2026, 12, 30]),
            ("this week", [2026, 12, 28], [2027, 1, 4]),
            ("from last week", [2026, 12, 21], [2026, 12, 28]),
            ("the last 7 days", [2026, 12, 26], [2027, 1, 2]),
            ("the last two weeks", [2026, 12, 19], [2027, 1, 2]),
            ("on monday", [2026, 12, 28], [2026, 12, 29]),
            ("last friday", [2026, 12, 25], [2026, 12, 26]),
            ("this month", [2027, 1, 1], [2027, 2, 1]),
            ("last month", [2026, 12, 1], [2027, 1, 1]),
            ("last year", [2026, 1, 1], [2027, 1, 1]),
            ("in march", [2026, 3, 1], [2026, 4, 1]),
            ("in january", [2027, 1, 1], [2027, 2, 1]),
            ("december 2025", [2025, 12, 1], [2026, 1, 1]),
            ("in 2024", [2024, 1, 1], [2025, 1, 1]),
            ("on march 5", [2026, 3, 5], [2026, 3, 6]),
            ("on the fifth of march", [2026, 3, 5], [2026, 3, 6]),
            ("on the 5th of march 2024", [2024, 3, 5], [2024, 3, 6]),
            ("on december twenty first", [2026, 12, 21], [2026, 12, 22]),
            ("since monday", [2026, 12, 28], [2027, 1, 2]),
            ("since march", [2026, 3, 1], [2027, 1, 2]),
        ] {
            assert_eq!(span(words, NOW), Some((day(from), day(to))), "{words}");
        }
    }

    #[test]
    fn a_part_of_a_day_has_hours() {
        for (words, from, to) in [
            (
                "this morning",
                [2027, 1, 1, 0, 0, 0],
                [2027, 1, 1, 12, 0, 0],
            ),
            (
                "last night",
                [2026, 12, 31, 18, 0, 0],
                [2027, 1, 1, 6, 0, 0],
            ),
            (
                "yesterday evening",
                [2026, 12, 31, 17, 0, 0],
                [2027, 1, 1, 0, 0, 0],
            ),
        ] {
            assert_eq!(span(words, NOW), Some((from, to)), "{words}");
        }
    }

    #[test]
    fn a_week_ago_is_about_that_day() {
        let (from, to) = span("a week ago", NOW).unwrap();
        assert!(from < [2026, 12, 25, 0, 0, 0] && to > [2026, 12, 26, 0, 0, 0]);
        let (from, to) = span("two months ago", NOW).unwrap();
        assert!(from < [2026, 11, 1, 0, 0, 0] && to > [2026, 11, 3, 0, 0, 0]);
    }

    #[test]
    fn what_names_no_day_is_none() {
        for words in [
            "",
            "may",
            "march",
            "2026",
            "last",
            "last pictures",
            "last 3 pictures",
            "last 0 days",
            "99999999 years ago",
            "the",
            "since",
            "on 45 march",
            "march report",
        ] {
            assert_eq!(span(words, NOW), None, "{words}");
        }
    }

    #[test]
    fn a_leap_year_and_the_ends_of_months_are_right() {
        let now = [2028, 3, 1, 0, 0, 0];
        assert_eq!(
            span("yesterday", now),
            Some((day([2028, 2, 29]), day([2028, 3, 1])))
        );
        assert_eq!(
            span("last month", now),
            Some((day([2028, 2, 1]), day([2028, 3, 1])))
        );
        // Not every month has one, so it is the last one that there is.
        let (from, _) = span("on february 31", [2027, 5, 1, 0, 0, 0]).unwrap();
        assert_eq!(from, day([2027, 2, 28]));
    }

    #[test]
    fn every_day_becomes_the_same_day_again() {
        let mut day = Day::from(1899, 12, 31);
        for _ in 0..150_000 {
            let [year, month, number] = day.date();
            assert_eq!(Day::from(year, month, number), day);
            let next = day.plus(1);
            assert!(next.date() > day.date());
            day = next;
        }
        assert_eq!(Day::from(1970, 1, 1), Day(0));
        assert_eq!(Day::from(2027, 1, 1).weekday(), 4);
    }

    #[test]
    fn a_clock_that_shows_nonsense_does_no_harm() {
        for now in [
            [0; 6],
            [-5, 0, 0, 0, 0, 0],
            [i32::MAX; 6],
            [2027, 13, 45, 0, 0, 0],
        ] {
            for words in ["yesterday", "last week", "in march", "last year"] {
                let (from, to) = span(words, now).unwrap();
                assert!(from <= to, "{words} {now:?}");
            }
        }
    }
}
