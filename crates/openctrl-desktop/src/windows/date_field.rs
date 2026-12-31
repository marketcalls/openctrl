//! The fields that web pages have for a day, a time or both. Each is a row of small ones, one for each number.
//!
//! What the browser says about the whole field stays the old one after it was changed, so only the small ones tell what is in it.

use super::kind::is;
use super::uia::{Element, Failed, decimal, text};
use openctrl_core::moment::Moment;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

/// What one of the small fields holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Day,
    Month,
    Year,
    Hour,
    /// From 1 to 12.
    HourOfHalf,
    Minute,
    Second,
    /// Before or after noon.
    Half,
}

/// What is in a field for a date or a time.
pub enum Small {
    Known(Vec<(Part, Element)>),
    /// Such as a week, or a day in a month without a name. Nothing is typed there.
    Unknown(Vec<Element>),
}

/// What they hold, by the least and the largest number that each can take, because their names are in the language of the computer. A
/// page that allows only some days or hours narrows these numbers. The day stands before the time in every language.
///
/// Nothing if one of them is unknown.
fn parts(limits: &[(i32, i32)]) -> Option<Vec<Part>> {
    // Neither a week nor a minute goes so far.
    let year = limits.iter().position(|it| it.1 >= 1000);
    let (day, time) = match year {
        Some(_) => limits.split_at_checked(3)?,
        None => limits.split_at(0),
    };
    let mut parts = match year {
        Some(year) => parts_of_day(day, year)?,
        None => Vec::new(),
    };
    parts.extend(parts_of_time(time)?);
    (!parts.is_empty()).then_some(parts)
}

fn parts_of_day(limits: &[(i32, i32)], year: usize) -> Option<Vec<Part>> {
    let others: Vec<usize> = (0..limits.len()).filter(|it| *it != year).collect();
    let &[one, other] = &others[..] else {
        return None;
    };
    // Browsers narrow the days only if there is but one month, and then none other can be chosen.
    let is_month = |it: usize, day: usize| {
        let (month, day) = (limits[it], limits[day]);
        month.1 <= 12 && day.1 <= 31 && (day.1 > 12 || month.0 == month.1 && day.0 != day.1)
    };
    let month = match (is_month(one, other), is_month(other, one)) {
        (true, false) => one,
        (false, true) => other,
        _ => return None,
    };
    let part = |it| match it {
        it if it == year => Part::Year,
        it if it == month => Part::Month,
        _ => Part::Day,
    };
    Some((0..limits.len()).map(part).collect())
}

fn parts_of_time(limits: &[(i32, i32)]) -> Option<Vec<Part>> {
    use Part::{Half, Hour, HourOfHalf, Minute, Second};
    const HALF: (i32, i32) = (1, 2);
    const OF_HALF: (i32, i32) = (1, 12);
    let parts = match limits {
        [] => return Some(Vec::new()),
        [HALF, OF_HALF, _] => vec![Half, HourOfHalf, Minute],
        [OF_HALF, _, HALF] => vec![HourOfHalf, Minute, Half],
        [HALF, OF_HALF, _, _] => vec![Half, HourOfHalf, Minute, Second],
        [OF_HALF, _, _, HALF] => vec![HourOfHalf, Minute, Second, Half],
        [_, _] => vec![Hour, Minute],
        [_, _, _] => vec![Hour, Minute, Second],
        _ => return None,
    };
    let fits = |(part, limits): (&Part, &(i32, i32))| {
        let most = if *part == Hour { 23 } else { 59 };
        limits.0 >= 0 && limits.1 <= most
    };
    parts.iter().zip(limits).all(fits).then_some(parts)
}

/// The small fields in the order of the page. `inside` is what is directly in the field. Nothing if it has none.
pub fn small_fields(mut inside: Vec<Element>) -> Result<Option<Small>, Failed> {
    inside.retain(|it| it.number(UIA_ControlTypePropertyId) == Some(is::SPINNER));
    if inside.is_empty() {
        return Ok(None);
    }
    let number = |it: &Element, which| {
        let number = said_by(it, which)?;
        Ok::<_, Failed>(number.and_then(|it| decimal(&it)))
    };
    let mut limits = Vec::new();
    for it in &inside {
        let least = number(it, UIA_RangeValueMinimumPropertyId)?;
        let most = number(it, UIA_RangeValueMaximumPropertyId)?;
        limits.extend(
            least
                .zip(most)
                .map(|(least, most)| (least as i32, most as i32)),
        );
    }
    let limits = Some(limits).filter(|it| it.len() == inside.len());
    Ok(Some(match limits.and_then(|it| parts(&it)) {
        Some(parts) => Small::Known(parts.into_iter().zip(inside).collect()),
        None => Small::Unknown(inside),
    }))
}

/// Nothing if it does not have that. An app that did not answer may have it.
fn said_by(element: &Element, which: UIA_PROPERTY_ID) -> Result<Option<VARIANT>, Failed> {
    match element.now(which) {
        Err(failed) if failed.is_nothing() => Ok(None),
        answer => answer.map(Some),
    }
}

/// Nothing if this small field is empty.
pub fn number_in(part: &Element) -> Result<Option<u32>, Failed> {
    let number = said_by(part, UIA_RangeValueValuePropertyId)?.and_then(|it| decimal(&it));
    Ok(number
        .zip(shown_in(part)?)
        .and_then(|(number, shown)| filled(number as u32, &shown)))
}

fn shown_in(part: &Element) -> Result<Option<String>, Failed> {
    Ok(said_by(part, UIA_ValueValuePropertyId)?.and_then(|it| text(&it)))
}

/// An empty one says 0, and shows it with one digit. An hour or a minute has two.
fn filled(number: u32, shown: &str) -> Option<u32> {
    (number > 0 || shown.chars().count() > 1).then_some(number)
}

/// What is in all of them, such as "2027-01-15 14:00". Only the day or the time if something of the other one is missing.
pub fn in_words(small: &Small) -> Result<String, Failed> {
    match small {
        Small::Known(parts) => {
            let numbers = parts.iter().map(|(part, it)| Ok((*part, number_in(it)?)));
            Ok(said(&numbers.collect::<Result<Vec<_>, Failed>>()?))
        }
        // As the page shows it.
        Small::Unknown(all) => {
            let mut words = Vec::new();
            for it in all {
                if number_in(it)?.is_some() {
                    words.extend(shown_in(it)?);
                }
            }
            Ok(words.join(" "))
        }
    }
}

fn said(numbers: &[(Part, Option<u32>)]) -> String {
    let Some(moment) = moment(numbers) else {
        return String::new();
    };
    let second = numbers.iter().find(|it| it.0 == Part::Second);
    match second.and_then(|it| it.1).filter(|_| moment.time.is_some()) {
        Some(second) => format!("{moment}:{second:02}"),
        None => moment.to_string(),
    }
}

fn moment(numbers: &[(Part, Option<u32>)]) -> Option<Moment> {
    let of = |part| numbers.iter().find(|it| it.0 == part)?.1;
    let day = || Some([of(Part::Year)?, of(Part::Month)?, of(Part::Day)?]);
    let half = || Some(of(Part::HourOfHalf)? % 12 + if of(Part::Half)? == 2 { 12 } else { 0 });
    let time = || Some((of(Part::Hour).or_else(half)?, of(Part::Minute)?));
    let moment = Moment {
        day: day(),
        time: time(),
    };
    (moment.day.is_some() || moment.time.is_some()).then_some(moment)
}

#[cfg(test)]
mod tests {
    use super::*;

    const YEAR: (i32, i32) = (1, 275_760);

    #[test]
    fn the_small_fields_are_known_by_their_numbers_in_every_order() {
        use Part::{Day, Half, Hour, HourOfHalf, Minute, Month, Year};
        let day = [(1, 31), (1, 12), YEAR];
        assert_eq!(parts(&day), Some(vec![Day, Month, Year]));
        let american = [(1, 12), (1, 31), YEAR, (1, 12), (0, 59), (1, 2)];
        let expected = vec![Month, Day, Year, HourOfHalf, Minute, Half];
        assert_eq!(parts(&american), Some(expected));
        assert_eq!(parts(&[(0, 23), (0, 59)]), Some(vec![Hour, Minute]));
        let half = [(1, 12), (0, 59), (1, 2)];
        assert_eq!(parts(&half), Some(vec![HourOfHalf, Minute, Half]));
        let first = [(1, 2), (1, 12), (0, 59)];
        assert_eq!(parts(&first), Some(vec![Half, HourOfHalf, Minute]));
        // A month without a day, a week, and no small fields at all.
        for unknown in [&[(1, 12), YEAR][..], &[(1, 53), YEAR], &[(0, 59)], &[]] {
            assert_eq!(parts(unknown), None, "{unknown:?}");
        }
    }

    /// Pages for bookings and birthdays do that. The browser then narrows the numbers of the small fields.
    #[test]
    fn the_small_fields_are_known_if_the_page_allows_only_some_days_or_hours() {
        use Part::{Day, Half, Hour, HourOfHalf, Minute, Month, Second, Year};
        let year = (2027, 2027);
        let known = [Day, Month, Year];
        assert_eq!(parts(&[(1, 31), (1, 12), year]), Some(known.into()));
        assert_eq!(parts(&[(1, 31), (3, 4), year]), Some(known.into()));
        assert_eq!(parts(&[(5, 20), (3, 3), year]), Some(known.into()));
        assert_eq!(parts(&[(1, 31), (1, 12), (1900, 2026)]), Some(known.into()));
        // Only a month that is the only one lets the page narrow the days.
        assert_eq!(parts(&[(5, 9), (3, 3), year]), Some(known.into()));
        let american = Some(vec![Month, Day, Year]);
        assert_eq!(parts(&[(3, 3), (5, 9), year]), american);
        assert_eq!(parts(&[(3, 3), (5, 5), year]), None, "which is the day");
        assert_eq!(parts(&[(9, 17), (0, 59)]), Some(vec![Hour, Minute]));
        assert_eq!(parts(&[(9, 9), (10, 50)]), Some(vec![Hour, Minute]));
        assert_eq!(parts(&[(1, 12), (0, 59)]), Some(vec![Hour, Minute]));
        let seconds = Some(vec![Hour, Minute, Second]);
        assert_eq!(parts(&[(0, 23), (0, 59), (0, 59)]), seconds);
        let all = [(1, 31), (1, 12), year, (1, 12), (0, 59), (0, 59), (1, 2)];
        let expected = vec![Day, Month, Year, HourOfHalf, Minute, Second, Half];
        assert_eq!(parts(&all), Some(expected));
    }

    #[test]
    fn the_numbers_of_the_small_fields_are_one_date() {
        use Part::{Day, Half, Hour, HourOfHalf, Minute, Month, Second, Year};
        let words = |all: &[(Part, Option<u32>)]| Some(said(all)).filter(|it| !it.is_empty());
        let day = [(Day, Some(5)), (Month, Some(3)), (Year, Some(2027))];
        assert_eq!(words(&day).as_deref(), Some("2027-03-05"));
        let both = [&day[..], &[(Hour, Some(0)), (Minute, Some(5))]].concat();
        assert_eq!(words(&both).as_deref(), Some("2027-03-05 00:05"));
        for (hour, half, expected) in [
            (12, 1, "00:30"),
            (11, 1, "11:30"),
            (12, 2, "12:30"),
            (2, 2, "14:30"),
        ] {
            let time = [
                (HourOfHalf, Some(hour)),
                (Minute, Some(30)),
                (Half, Some(half)),
            ];
            assert_eq!(words(&time).as_deref(), Some(expected));
        }
        assert_eq!(words(&[(Hour, Some(14)), (Minute, None)]), None);
        let seconds = [(Hour, Some(14)), (Minute, Some(30)), (Second, Some(5))];
        assert_eq!(words(&seconds).as_deref(), Some("14:30:05"));
        // Whoever set only the time has to see that, and that the day is missing.
        let time = [
            (Day, None),
            (Month, None),
            (Year, None),
            (Hour, Some(14)),
            (Minute, Some(30)),
        ];
        assert_eq!(words(&time).as_deref(), Some("14:30"));
    }

    #[test]
    fn an_empty_small_field_is_not_the_hour_0() {
        assert_eq!(filled(0, "0"), None);
        assert_eq!(filled(0, "00"), Some(0));
        assert_eq!(filled(9, "09"), Some(9));
    }
}
