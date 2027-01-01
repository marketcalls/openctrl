//! Sets the fields that web pages have for a day, a time or both. Nobody can write a text into them. Each is a row of small ones, one
//! for each number, in the order that the person is used to.

use super::super::date_field::{Part, Small, number_in, small_fields};
use super::super::desk::Desk;
use super::super::find::Found;
use super::super::input::letters::NO_TYPING;
use super::super::input::{half_done, key};
use super::super::uia::{Element, Failed};
use super::keyboard::BACKSPACE;
use super::{Done, SIGN, uncover, wait_until};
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

const UNKNOWN: &str = "I cannot fill in this kind of field, such as one for a week or a month. Press the button in it and choose there.";

/// What to do in one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Fill {
    /// With so many digits.
    Number(u32, usize),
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
    let two = |number: u32| Fill::Number(number, 2);
    let fill = |part: &Part| match part {
        Part::Year => wanted.day.map(|it| Fill::Number(it[0], 4)),
        Part::Month => wanted.day.map(|it| two(it[1])),
        Part::Day => wanted.day.map(|it| two(it[2])),
        Part::Hour => wanted.time.map(|it| two(it.0)),
        Part::HourOfHalf => wanted.time.map(|it| two((it.0 + 11) % 12 + 1)),
        Part::Minute => wanted.time.map(|it| two(it.1)),
        // Without them the page takes the time for unfinished.
        Part::Second => wanted.time.map(|_| two(0)),
        Part::Half => wanted
            .time
            .map(|it| Fill::Choice(if it.0 < 12 { 1 } else { 2 })),
    };
    Some(parts.iter().map(fill).collect())
}

impl Fill {
    fn number(&self) -> u32 {
        match self {
            Fill::Number(number, _) | Fill::Choice(number) => *number,
        }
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
        match small_fields(self.uia.inside(element)?)? {
            None => Ok(None),
            Some(Small::Known(parts)) => Ok(Some(parts)),
            Some(Small::Unknown(_)) => Err(Trouble::Failed(UNKNOWN.into())),
        }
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
        // What the field itself says stays the old one. What nobody named must not change either.
        let numbers = || {
            let numbers = parts.iter().map(|(_, it)| number_in(it));
            numbers.collect::<Result<Vec<_>, Failed>>()
        };
        let before = numbers()?;
        let wanted = before.iter().zip(&fills);
        let wanted: Vec<_> = wanted
            .map(|(now, fill)| fill.as_ref().map_or(*now, |it| Some(it.number())))
            .collect();
        let is_there = || numbers().is_ok_and(|it| it == wanted);
        if is_there() {
            return Ok(None);
        }
        let mut begun = false;
        for ((_, part), fill) in parts.iter().zip(&fills) {
            let Some(fill) = fill else { continue };
            let is_filled = || number_in(part) == Ok(Some(fill.number()));
            // The page may have switched it off, because there is nothing else to choose.
            if is_filled() {
                continue;
            }
            // Now and then a page misses a digit. Typing them once more only replaces what is there.
            for again in [false, true] {
                let done = self.fill_part(found, part, fill, again, signal);
                done.map_err(|trouble| half_done(begun, trouble))?;
                begun = true;
                if wait_until(SIGN / 2, is_filled) {
                    break;
                }
            }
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
        again: bool,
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
        // The parts of a date do not show letter by letter what arrives in them.
        if uncover(found.window()?)? {
            return Err(Trouble::Failed(NO_TYPING.into()));
        }
        if again {
            // Otherwise the new digits are added to those that did arrive.
            self.keyboard(found, false, signal)?
                .send_key(&key(BACKSPACE), || Ok(()))?;
        }
        match fill {
            Fill::Number(number, digits) => {
                let digits = format!("{number:0digits$}");
                self.send(found, &digits, None, "", signal)
            }
            Fill::Choice(choice) => {
                let is_chosen = || number_in(part) == Ok(Some(*choice));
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
        let two = |it| Some(Fill::Number(it, 2));
        let filled = |parts: &[Part], words: &str| fills(parts, &Moment::read(words).unwrap());
        let day = [Day, Month, Year];
        let expected = vec![two(5), two(3), Some(Fill::Number(2027, 4))];
        assert_eq!(filled(&day, "2027-03-05"), Some(expected));
        assert_eq!(filled(&day, "14:30"), None);
        assert_eq!(filled(&day, "2027-03-05 14:30"), None);
        assert_eq!(filled(&[Month, Year], "2027-03-05"), None);
        let both = [Day, Month, Year, Hour, Minute];
        let expected = vec![None, None, None, two(14), two(30)];
        assert_eq!(filled(&both, "2:30 pm"), Some(expected));
        let seconds = [Hour, Minute, Part::Second];
        let expected = vec![two(14), two(30), two(0)];
        assert_eq!(filled(&seconds, "14:30"), Some(expected));
        let half = [HourOfHalf, Minute, Half];
        for (words, hour, choice) in [
            ("00:30", 12, 1),
            ("11:30", 11, 1),
            ("12:30", 12, 2),
            ("14:30", 2, 2),
        ] {
            let expected = vec![two(hour), two(30), Some(Fill::Choice(choice))];
            assert_eq!(filled(&half, words), Some(expected), "{words}");
        }
    }
}
