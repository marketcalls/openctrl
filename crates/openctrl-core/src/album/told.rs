//! Says what somebody looks for, so that it can stand in the field for searching and be changed there.

use super::day::{MONTHS, Stretch, UNIT_DAYS, WEEKDAYS, When, around, part_of_day};
use super::{Kind, Search};

impl Search {
    /// Such as "pictures from Mail from last week with invoice". Whoever reads that with [`typed`](super::typed) gets the same again.
    pub fn in_words(&self) -> String {
        let nothing_else = Search {
            words: self.words.clone(),
            ..Search::default()
        };
        if *self == nothing_else {
            return self.words.join(" ");
        }
        let kind = match self.kind {
            Some(Kind::Picture) => Some("pictures"),
            Some(Kind::Video) => Some("videos"),
            Some(Kind::Moving) => Some("moving gifs"),
            None => None,
        };
        let parts = [
            self.most.map(|most| format!("last {most}")),
            kind.map(String::from),
            self.app.as_ref().map(|app| format!("from {app}")),
            self.when.map(|when| when.in_words()),
            self.own_word.as_ref().map(|own| format!("tagged {own}")),
            (!self.words.is_empty()).then(|| format!("with {}", self.words.join(" "))),
        ];
        let parts: Vec<_> = parts.into_iter().flatten().collect();
        parts.join(" ")
    }
}

impl When {
    /// With "from" or "since" before it.
    fn in_words(self) -> String {
        let begins = if self.since { "since" } else { "from" };
        format!("{begins} {}", self.stretch.in_words())
    }
}

impl Stretch {
    fn in_words(self) -> String {
        match self {
            Stretch::Days { ago, count } => days(ago, count),
            Stretch::Hours { ago, from, to } => {
                let is_it = |part: &&str| part_of_day(part) == Some((from, to));
                let part = ["morning", "afternoon", "evening"].into_iter().find(is_it);
                match (part, ago) {
                    (Some(part), 0) => format!("this {part}"),
                    (Some(part), _) => format!("yesterday {part}"),
                    (None, _) => "last night".into(),
                }
            }
            Stretch::Weekday(day) => with_capital(WEEKDAYS[usize::from(day % 7)]),
            Stretch::Week(ago) => this_or_last(ago, "week"),
            Stretch::Month(ago) => this_or_last(ago, "month"),
            Stretch::Year(ago) => this_or_last(ago, "year"),
            Stretch::Named { month, year } => with_year(month_name(month), year),
            Stretch::Date { day, month, year } => {
                with_year(format!("{day} {}", month_name(month)), year)
            }
            Stretch::In(year) => year.to_string(),
        }
    }
}

fn days(ago: u32, count: u32) -> String {
    match (ago, count) {
        (0, 1) => return "today".into(),
        (1, 1) => return "yesterday".into(),
        _ => {}
    }
    if ago + 1 == count {
        return format!("the last {count} days");
    }
    // "A month ago" means a few days around that one.
    let unit = UNIT_DAYS
        .iter()
        .find(|(_, length)| count == around(*length) * 2 + 1);
    let (name, length) = unit.copied().unwrap_or(UNIT_DAYS[0]);
    match ago.saturating_sub(around(length)) / length {
        1 => format!("1 {name} ago"),
        many => format!("{many} {name}s ago"),
    }
}

fn this_or_last(ago: u32, unit: &str) -> String {
    match ago {
        0 => format!("this {unit}"),
        _ => format!("last {unit}"),
    }
}

/// From 1.
fn month_name(month: u8) -> String {
    let place = usize::from(month.clamp(1, 12)) - 1;
    with_capital(MONTHS[place])
}

fn with_year(name: String, year: Option<i32>) -> String {
    match year {
        Some(year) => format!("{name} {year}"),
        None => name,
    }
}

/// Only for the names of days and months, which are in plain letters.
fn with_capital(name: &str) -> String {
    let (first, rest) = name.split_at(1);
    first.to_uppercase() + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::{Does, read, typed};

    fn searched(text: &str) -> Search {
        match read(text).unwrap_or_else(|| panic!("{text}")).does {
            Does::Show(search) | Does::Narrow(search) => search,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn what_was_said_can_stand_in_the_field() {
        for (said, field) in [
            ("show my pictures", "pictures"),
            ("show my moving gifs", "moving gifs"),
            ("show my last 5 screenshots", "last 5 pictures"),
            (
                "the picture with the invoice from last week",
                "pictures from last week with invoice",
            ),
            (
                "find my screenshots from Tables last week",
                "pictures from Tables from last week",
            ),
            (
                "find the video called Summer Holiday",
                "videos tagged Summer Holiday",
            ),
            ("only those from yesterday", "from yesterday"),
            ("only those since monday", "since Monday"),
            (
                "the screenshot that says access denied",
                "pictures with access denied",
            ),
        ] {
            let search = searched(said);
            assert_eq!(search.in_words(), field, "{said}");
            assert_eq!(typed(field), search, "{field}");
        }
        assert_eq!(typed("invoice access").in_words(), "invoice access");
        assert_eq!(Search::default().in_words(), "");
    }

    #[test]
    fn every_day_that_is_understood_can_be_said_again() {
        for day in [
            "today",
            "yesterday",
            "the day before yesterday",
            "3 days ago",
            "a week ago",
            "two weeks ago",
            "two months ago",
            "a year ago",
            "this week",
            "last week",
            "this month",
            "last month",
            "this year",
            "last year",
            "the last 7 days",
            "the last two weeks",
            "monday",
            "last friday",
            "this morning",
            "this evening",
            "last night",
            "yesterday afternoon",
            "in march",
            "in may 2026",
            "december 2025",
            "on the 5th of march 2024",
            "on december twenty first",
            "in 2024",
            "since march",
            "since last week",
        ] {
            let search = typed(day);
            assert!(search.when.is_some(), "{day}");
            let told = search.in_words();
            assert_eq!(typed(&told), search, "{day}: {told}");
            let more = Search {
                kind: Some(Kind::Picture),
                words: vec!["invoice".into()],
                ..search
            };
            let told = more.in_words();
            assert_eq!(typed(&told), more, "{day}: {told}");
        }
    }
}
