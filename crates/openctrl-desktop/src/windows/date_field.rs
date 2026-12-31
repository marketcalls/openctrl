//! The fields that web pages have for a day, a time or both. Each is a row of small ones, one for each number.
//!
//! What the browser says about the whole field stays the old one after it was changed, so only the small ones tell what is in it.

use super::kind::is;
use super::uia::{Element, decimal, text};
use openctrl_core::moment::Moment;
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
    /// Before or after noon.
    Half,
}

/// What they hold, by the least and the largest number that each can take, because their names are in the language of the computer.
/// Nothing if one of them is unknown, such as the week, and then nothing is typed.
fn parts(limits: &[(i32, i32)]) -> Option<Vec<Part>> {
    let is_year = |most: i32| most >= 9999;
    let has_year = limits.iter().any(|it| is_year(it.1));
    let mut parts = Vec::new();
    for limits in limits {
        let part = match limits {
            (1, 31) => Part::Day,
            // The day stands before the time in every language.
            (1, 12) if has_year && !parts.contains(&Part::Month) => Part::Month,
            (1, 12) => Part::HourOfHalf,
            (0, 23) => Part::Hour,
            (0, 59) => Part::Minute,
            (1, 2) => Part::Half,
            (_, most) if is_year(*most) => Part::Year,
            _ => return None,
        };
        if parts.contains(&part) {
            return None;
        }
        parts.push(part);
    }
    (!parts.is_empty()).then_some(parts)
}

/// The small fields in the order of the page. `inside` is what is directly in the field. Nothing if this is no field of that kind.
pub fn small_fields(mut inside: Vec<Element>) -> Option<Vec<(Part, Element)>> {
    inside.retain(|it| it.number(UIA_ControlTypePropertyId) == Some(is::SPINNER));
    let number = |it: &Element, which| decimal(&it.now(which).ok()?).map(|it| it as i32);
    let limits = |it| {
        let least = number(it, UIA_RangeValueMinimumPropertyId)?;
        Some((least, number(it, UIA_RangeValueMaximumPropertyId)?))
    };
    let limits: Option<Vec<_>> = inside.iter().map(limits).collect();
    Some(parts(&limits?)?.into_iter().zip(inside).collect())
}

/// Nothing if this small field is empty.
pub fn number_in(part: &Element) -> Option<u32> {
    let number = decimal(&part.now(UIA_RangeValueValuePropertyId).ok()?)?;
    let shown = text(&part.now(UIA_ValueValuePropertyId).ok()?)?;
    filled(number as u32, &shown)
}

/// An empty one says 0, and shows it with one digit. An hour or a minute has two.
fn filled(number: u32, shown: &str) -> Option<u32> {
    (number > 0 || shown.chars().count() > 1).then_some(number)
}

/// What is in all of them, such as "2027-01-15 14:00". Only the day or the time if something of the other one is missing.
pub fn in_words(parts: &[(Part, Element)]) -> String {
    let numbers: Vec<_> = parts
        .iter()
        .map(|(part, it)| (*part, number_in(it)))
        .collect();
    moment(&numbers).map_or(String::new(), |it| it.to_string())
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
        // A week, seconds, a page that allows only some days, and no small fields at all.
        for unknown in [
            &[(1, 53), YEAR][..],
            &[(0, 23), (0, 59), (0, 59)],
            &[(10, 20), (1, 12), YEAR],
            &[],
        ] {
            assert_eq!(parts(unknown), None, "{unknown:?}");
        }
    }

    #[test]
    fn the_numbers_of_the_small_fields_are_one_date() {
        use Part::{Day, Half, Hour, HourOfHalf, Minute, Month, Year};
        let words = |all: &[(Part, Option<u32>)]| moment(all).map(|it| it.to_string());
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
