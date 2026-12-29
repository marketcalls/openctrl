//! Dates of the system. They are written in one way whatever the language of the computer, so that every AI reads them right
//! and can write them the same way.

use super::ax::Value;
use objc2_core_foundation::{
    CFDateFormatter, CFDateFormatterStyle, CFLocale, CFRetained, CFString,
};
use openctrl_core::moment::Moment;
use std::ptr;

/// In the time zone of the computer, such as "2027-01-15 14:00". The value is the one that the system uses: seconds since the
/// beginning of 2001.
pub fn in_words(at: f64) -> Option<String> {
    // SAFETY: documented to take nothing for the allocator. The formatter is there.
    let text =
        unsafe { CFDateFormatter::new_string_with_absolute_time(None, Some(&*formatter()?), at) }?;
    Some(text.to_string())
}

/// The date that these words mean. What they do not name stays as it is `now`.
pub fn read(words: &str, now: f64) -> Option<Value> {
    // A line break is a key to press, and would get lost.
    if words.contains(['\n', '\r', '\t']) {
        return None;
    }
    let wanted = Moment::read(&in_words(now)?)?.with(&Moment::read(words)?);
    let text = CFString::from_str(&wanted.to_string());
    let mut at = 0.0;
    // SAFETY: documented to take nothing for the range, and then the whole text has to be a date. `at` lives longer than the call.
    let is_one = unsafe {
        formatter()?.absolute_time_from_string(Some(&text), ptr::null_mut(), &raw mut at)
    };
    (is_one && in_words(at)? == wanted.to_string()).then_some(Value::Date(at))
}

fn formatter() -> Option<CFRetained<CFDateFormatter>> {
    let none = CFDateFormatterStyle::NoStyle;
    // The one that is the same everywhere, with the calendar that the format needs.
    let locale = CFLocale::new(None, Some(&CFString::from_str("en_US_POSIX")))?;
    // SAFETY: documented to take nothing for the allocator.
    let formatter = unsafe { CFDateFormatter::new(None, Some(&locale), none, none) }?;
    // SAFETY: the format is a text of the kind that is documented.
    unsafe { formatter.set_format(Some(&CFString::from_str("yyyy-MM-dd HH:mm"))) };
    Some(formatter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_the_same_after_it_was_written_and_read() {
        // The last ones are on days on which clocks change in many countries.
        for words in [
            "2027-01-15 14:00",
            "1999-12-31 23:59",
            "2027-03-28 12:00",
            "2027-10-31 12:00",
        ] {
            let Some(Value::Date(at)) = read(words, 0.0) else {
                panic!("{words}")
            };
            assert_eq!(in_words(at).as_deref(), Some(words));
        }
        assert_eq!(read("2027-02-30", 0.0), None);
        assert_eq!(read("14:00\n", 0.0), None);
    }
}
