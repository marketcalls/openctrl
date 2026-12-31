//! Sets the fields that web pages have for a day, a time or both. Nobody can write a text into them. Each is a row of small ones, one
//! for each number, in the order that the person is used to.

use super::super::date_field::{Part, number_in, small_fields};
use super::super::desk::Desk;
use super::super::find::Found;
use super::super::input::{half_done, key};
use super::super::uia::Element;
use super::{Done, SIGN, wait_until};
use openctrl_core::moment::Moment;
use openctrl_core::screen::{Role, Signal, Trouble};
use std::time::Duration;
use windows::Win32::UI::Accessibility::*;

const UP: u16 = 0x26;
/// How long a page takes to go on to the next small field.
const MOVES_ON: Duration = Duration::from_millis(100);
const HOLDS_A_DATE: &str = "This field holds a date or a time. Write it like \u{201c}2027-01-15 14:00\u{201d}, or only the day or only \
    the time.";
const NOT_TAKEN: &str =
    "The field did not take this date. It holds another one now, or still the old one.";

/// What to do in one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Fill {
    Digits(String),
    /// The first or the second choice. Its name is in the language of the computer, so it is chosen with an arrow.
    Choice(u32),
}

/// What to do in each, or nothing where the words say nothing about it. Nothing at all if they name something that this field does not
/// have.
fn fills(parts: &[Part], wanted: &Moment) -> Option<Vec<Option<Fill>>> {
    let has = |all: &[Part]| all.iter().all(|it| parts.contains(it));
    let has_day = has(&[Part::Year, Part::Month, Part::Day]);
    let has_time =
        has(&[Part::Hour, Part::Minute]) || has(&[Part::HourOfHalf, Part::Minute, Part::Half]);
    if wanted.day.is_some() && !has_day || wanted.time.is_some() && !has_time {
        return None;
    }
    let two = |number: u32| Fill::Digits(format!("{number:02}"));
    let fill = |part: &Part| match part {
        Part::Year => wanted.day.map(|it| Fill::Digits(format!("{:04}", it[0]))),
        Part::Month => wanted.day.map(|it| two(it[1])),
        Part::Day => wanted.day.map(|it| two(it[2])),
        Part::Hour => wanted.time.map(|it| two(it.0)),
        Part::HourOfHalf => wanted.time.map(|it| two((it.0 + 11) % 12 + 1)),
        Part::Minute => wanted.time.map(|it| two(it.1)),
        Part::Half => wanted
            .time
            .map(|it| Fill::Choice(if it.0 < 12 { 1 } else { 2 })),
    };
    Some(parts.iter().map(fill).collect())
}

impl Fill {
    fn is_in(&self, part: &Element) -> bool {
        let wanted = match self {
            Fill::Digits(digits) => digits.parse().ok(),
            Fill::Choice(choice) => Some(*choice),
        };
        wanted.is_some() && number_in(part) == wanted
    }
}

impl Desk {
    /// The small fields of a field for a date or a time. Nothing if it is one of another kind.
    pub fn parts_of_date(&self, found: &Found) -> Result<Option<Vec<(Part, Element)>>, Trouble> {
        let (element, role) = (found.element()?, found.control()?.role);
        let has_text = element.flag(UIA_IsTextPatternAvailablePropertyId) == Some(true);
        if role != Role::TextField || !found.on_page || has_text {
            return Ok(None);
        }
        Ok(small_fields(self.uia.inside(element)?))
    }

    /// What the words do not name stays as it is.
    pub fn set_date(
        &mut self,
        found: &Found,
        parts: &[(Part, Element)],
        wanted: &str,
        signal: &Signal,
    ) -> Done {
        let kinds: Vec<_> = parts.iter().map(|it| it.0).collect();
        // A line break is a key to press, and would get lost.
        let wanted = Some(wanted).filter(|it| !it.contains(['\n', '\r', '\t']));
        let fills = wanted
            .and_then(Moment::read)
            .and_then(|it| fills(&kinds, &it));
        let fills = fills.ok_or_else(|| Trouble::Failed(HOLDS_A_DATE.into()))?;
        // What the field itself says stays the old one.
        let is_there = || {
            let mut filled = parts.iter().zip(&fills);
            filled.all(|((_, part), fill)| fill.as_ref().is_none_or(|it| it.is_in(part)))
        };
        if is_there() {
            return Ok(None);
        }
        let mut begun = false;
        for ((_, part), fill) in parts.iter().zip(&fills) {
            let Some(fill) = fill else { continue };
            let done = self.fill_part(found, part, fill, signal);
            done.map_err(|trouble| half_done(begun, trouble))?;
            begun = true;
        }
        match wait_until(SIGN, is_there) {
            true => Ok(None),
            false => Err(Trouble::Failed(NOT_TAKEN.into())),
        }
    }

    fn fill_part(
        &mut self,
        found: &Found,
        part: &Element,
        fill: &Fill,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        found.ready(signal)?;
        let has_focus = || self.uia.focus().is_ok_and(|it| it == *part);
        // The page goes on to the next one by itself when one is full. If it is asked for that as well, it loses the digits.
        if !wait_until(MOVES_ON, has_focus) {
            // SAFETY: the element belongs to this thread.
            let set = unsafe { part.raw.SetFocus() };
            if set.is_err() || !wait_until(SIGN, has_focus) {
                return Err(Trouble::LostFocus(String::new()));
            }
        }
        match fill {
            Fill::Digits(digits) => self.send(found, digits, None, "", signal),
            Fill::Choice(_) => {
                let is_chosen = || fill.is_in(part);
                // An empty one starts with the first.
                for _ in 0..2 {
                    if is_chosen() {
                        break;
                    }
                    let keyboard = self.keyboard(found, false, signal)?;
                    keyboard.send_key(&key(UP), || Ok(()))?;
                    wait_until(SIGN / 2, is_chosen);
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_words_name_is_filled_in() {
        use Part::{Day, Half, Hour, HourOfHalf, Minute, Month, Year};
        let digits = |it: &str| Some(Fill::Digits(it.into()));
        let filled = |parts: &[Part], words: &str| fills(parts, &Moment::read(words).unwrap());
        let day = [Day, Month, Year];
        let expected = vec![digits("05"), digits("03"), digits("2027")];
        assert_eq!(filled(&day, "2027-03-05"), Some(expected));
        assert_eq!(filled(&day, "14:30"), None);
        assert_eq!(filled(&day, "2027-03-05 14:30"), None);
        assert_eq!(filled(&[Month, Year], "2027-03-05"), None);
        let both = [Day, Month, Year, Hour, Minute];
        let expected = vec![None, None, None, digits("14"), digits("30")];
        assert_eq!(filled(&both, "2:30 pm"), Some(expected));
        let half = [HourOfHalf, Minute, Half];
        for (words, hour, choice) in [
            ("00:30", "12", 1),
            ("11:30", "11", 1),
            ("12:30", "12", 2),
            ("14:30", "02", 2),
        ] {
            let expected = vec![digits(hour), digits("30"), Some(Fill::Choice(choice))];
            assert_eq!(filled(&half, words), Some(expected), "{words}");
        }
    }
}
