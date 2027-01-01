//! Days as people name them. The clock of the person says what today is, so a test can make up any day.

use std::fmt;

/// Year, month, day, hour, minute, second.
type Time = [i32; 6];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// How a day is called today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Named {
    Today,
    Yesterday,
    /// One of the last seven, such as "Monday".
    Weekday(&'static str),
    /// "28 May", with the year if it is another one.
    Date(String),
}

/// As it stands alone.
impl fmt::Display for Named {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Named::Today => "Today",
            Named::Yesterday => "Yesterday",
            Named::Weekday(name) => name,
            Named::Date(date) => date,
        })
    }
}

/// Nothing if no calendar has such a day.
pub fn named(at: &Time, now: &Time) -> Option<Named> {
    let [year, month, day, ..] = *at;
    let month = MONTHS.get(usize::try_from(month - 1).ok()?)?;
    Some(match number(now) - number(at) {
        0 => Named::Today,
        1 => Named::Yesterday,
        2..7 => {
            // The first day that is counted was a Thursday.
            let weekday = (number(at) + 3).rem_euclid(7) as usize;
            Named::Weekday(DAYS[weekday])
        }
        _ if year == now[0] => Named::Date(format!("{day} {month}")),
        _ => Named::Date(format!("{day} {month} {year}")),
    })
}

/// Such as "Today, 10:42". After a week the day is enough. Empty if nobody knows when it was.
pub fn with_time(at: &Time, now: &Time) -> String {
    let [.., hour, minute, _] = *at;
    match named(at, now) {
        Some(Named::Today) if at[3..5] == now[3..5] => "Just now".into(),
        Some(Named::Date(date)) => date,
        Some(day) => format!("{day}, {hour:02}:{minute:02}"),
        None => String::new(),
    }
}

/// Counted from the first day of 1970. A year begins in March here, so that the day that some years have more is its last one.
fn number([year, month, day, ..]: &Time) -> i64 {
    let (year, month, day) = (i64::from(*year), i64::from(*month), i64::from(*day));
    let year = if month <= 2 { year - 1 } else { year };
    let month = (month + 9).rem_euclid(12);
    let era = year.div_euclid(400);
    let in_era = year.rem_euclid(400);
    let in_year = (153 * month + 2) / 5 + day - 1;
    era * 146_097 + in_era * 365 + in_era / 4 - in_era / 100 + in_year - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_as_a_calendar_does() {
        let day = |year, month, day| number(&[year, month, day, 0, 0, 0]);
        assert_eq!(day(1970, 1, 1), 0);
        assert_eq!(day(2024, 3, 1) - day(2024, 2, 28), 2);
        assert_eq!(day(2025, 3, 1) - day(2025, 2, 28), 1);
        assert_eq!(day(2027, 1, 1) - day(2026, 12, 31), 1);
        assert_eq!(day(2000, 3, 1) - day(2000, 2, 28), 2);
    }

    /// The first of January 2027 is a Friday.
    #[test]
    fn a_day_has_the_name_that_people_give_it() {
        let now = [2027, 1, 1, 10, 42, 30];
        let name = |year, month, day| named(&[year, month, day, 23, 59, 0], &now);
        assert_eq!(name(2027, 1, 1), Some(Named::Today));
        assert_eq!(name(2026, 12, 31), Some(Named::Yesterday));
        assert_eq!(name(2026, 12, 30), Some(Named::Weekday("Wednesday")));
        assert_eq!(name(2026, 12, 26), Some(Named::Weekday("Saturday")));
        assert_eq!(
            name(2026, 12, 25),
            Some(Named::Date("25 December 2026".into()))
        );
        // A clock that was set back.
        assert_eq!(name(2027, 3, 2), Some(Named::Date("2 March".into())));
        assert_eq!(name(2026, 13, 1), None);
        assert_eq!(name(0, 0, 0), None);
    }

    #[test]
    fn with_its_time_it_is_said_in_a_few_words() {
        let now = [2027, 1, 20, 11, 0, 0];
        for (at, expected) in [
            ([2027, 1, 20, 11, 0, 0], "Just now"),
            ([2027, 1, 20, 10, 42, 0], "Today, 10:42"),
            ([2027, 1, 19, 9, 5, 0], "Yesterday, 09:05"),
            ([2027, 1, 18, 9, 5, 0], "Monday, 09:05"),
            ([2027, 1, 3, 9, 5, 0], "3 January"),
            ([2026, 1, 3, 9, 5, 0], "3 January 2026"),
            ([0, 0, 0, 0, 0, 0], ""),
        ] {
            assert_eq!(with_time(&at, &now), expected);
        }
    }
}
