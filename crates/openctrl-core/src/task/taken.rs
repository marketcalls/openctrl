//! Whether a field holds what was written into it. A field may write a number, a time or a day its own way, complete a name, or
//! be empty again, because a message was sent. Everything else is something for the AI to look at.

use crate::moment::{Moment, can_be_the_day, day_without_year, parts_of_a_day};
use crate::safety::currency;

/// `is_whole` if nothing else belongs into the field. Signs alone say nothing.
pub(crate) fn took_all(value: &str, text: &str, is_whole: bool) -> bool {
    // Several fields can get such a text, and the list shows only the beginning of a long one.
    if text.contains(['\n', '\r', '\t']) || value.ends_with('\u{2026}') || value.trim().is_empty() {
        return true;
    }
    // Such as a person in the place of their address. Who gets a message is judged when it is sent.
    const STANDS_FOR_MORE: char = '\u{fffc}';
    if value.contains(STANDS_FOR_MORE) {
        return true;
    }
    // "9:30 PM" has the digits of "9:30" and is twelve hours off.
    if is_whole && let (Some(there), Some(wanted)) = (Moment::read(value), Moment::read(text)) {
        return there.has(&wanted);
    }
    // Only the field says which year it took, and that can be the wrong one.
    if is_whole
        && day_without_year(text).is_some()
        && Moment::read(value).is_some_and(|it| it.day.is_some())
    {
        return false;
    }
    if is_whole && means_the_same(value, text) {
        return true;
    }
    let text = text.trim_start_matches("https://");
    let text = text.trim_start_matches("http://");
    if is_whole && text.contains(char::is_numeric) && !text.contains(char::is_alphabetic) {
        let is_below = is_negative(value) || is_negative(text) && is_in_brackets(value);
        return amount(value) == amount(text) && is_below == is_negative(text);
    }
    letters(value).contains(&letters(text))
}

/// The same for a cell of a sheet, which can show less of a number than it holds: "3.14" for 3.14159, "5%" for 0.05.
pub(super) fn cell_took(value: &str, text: &str) -> bool {
    let value = value.trim();
    // Too narrow to show it
    let is_covered = !value.is_empty() && value.bytes().all(|it| it == b'#');
    let day = Moment::read(text).and_then(|it| it.day);
    is_covered
        || took_all(value, text, true)
        || is_rounded(value, text)
        || day.is_some_and(|day| can_be_the_day(value, day))
}

fn is_rounded(value: &str, text: &str) -> bool {
    // "1234" for "01234" is another text.
    let is_a_text = text.starts_with('0') && !text.starts_with(['.', ',']);
    let is_a_text = is_a_text && text[1..].starts_with(|it: char| it.is_ascii_digit());
    let fits = |shown: &(f64, f64)| {
        let (shown, step) = *shown;
        let mut typed = numbers(text).into_iter();
        typed.any(|(typed, _)| (shown - typed).abs() <= step * 0.5 * (1.0 + 1e-9))
    };
    !is_a_text && numbers(value).iter().any(fits)
}

/// What a number can mean, and how much its last digit is worth. "1,235" has two meanings, and "10. Mai" and "4-Mar" have none.
fn numbers(text: &str) -> Vec<(f64, f64)> {
    let is_digit = |it: char| it.is_ascii_digit();
    let is_number = |it: char| is_digit(it) || it == '.' || it == ',';
    let text = text.trim();
    let (text, hundredth) = match text.strip_suffix('%') {
        Some(text) => (text.trim_end(), 0.01),
        None => (text, 1.0),
    };
    let (Some(first), Some(last)) = (text.find(is_digit), text.rfind(is_digit)) else {
        return Vec::new();
    };
    // ".5", but not "Rs.500"
    let has_point = text[..first].ends_with(['.', ',']);
    let is_alone = |at: usize| !text[..at].ends_with(char::is_alphabetic);
    let first = first - usize::from(has_point && is_alone(first - 1));
    let is_around = |text: &str| {
        let mark = text.trim_matches(|it: char| it.is_whitespace() || "-\u{2212}+()".contains(it));
        mark.is_empty() || currency(mark).is_some()
    };
    if !is_around(&text[..first]) || !is_around(&text[last + 1..]) {
        return Vec::new();
    }
    let below = is_negative(text) || is_in_brackets(text);
    let text = &text[first..=last];
    let (digits, power) = match text.split_once(['E', 'e']) {
        Some((digits, power)) => match power.parse::<i32>() {
            Ok(power) => (digits, power),
            Err(_) => return Vec::new(),
        },
        None => (text, 0),
    };
    if !digits.chars().all(is_number) {
        return Vec::new();
    }
    let scale = 10_f64.powi(power) * hundredth * if below { -1.0 } else { 1.0 };
    let read = |point: Option<usize>| {
        let (whole, part) = point.map_or((digits, ""), |at| (&digits[..at], &digits[at + 1..]));
        let whole = whole.replace(['.', ','], "");
        let number: f64 = format!("0{whole}.{part}0").parse().ok()?;
        let places = i32::try_from(part.len()).ok()?;
        Some((number * scale, scale.abs() * 10_f64.powi(-places)))
    };
    // "1,234,567" has no point.
    let point = digits.rfind(['.', ',']);
    let point = point.filter(|&at| digits.matches(&digits[at..=at]).count() == 1);
    let has_groups = point.is_some_and(|at| at > 0 && digits.len() - at - 1 == 3);
    let all = [read(point), read(None).filter(|_| has_groups)];
    all.into_iter().flatten().collect()
}

/// "-250", "-$250" and "$-250"
fn is_negative(text: &str) -> bool {
    let mut before = text.chars().take_while(|it| !it.is_numeric());
    before.any(|it| it == '-' || it == '\u{2212}')
}

/// Sheets show what is below zero as "(250.00)".
fn is_in_brackets(text: &str) -> bool {
    let text = text.trim();
    text.starts_with('(') && text.ends_with(')')
}

fn letters(text: &str) -> String {
    let letters = text.chars().filter(|it| it.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

fn means_the_same(value: &str, text: &str) -> bool {
    fn is_same<T: PartialEq>(read: fn(&str) -> Option<T>, value: &str, text: &str) -> bool {
        read(text).is_some_and(|it| read(value) == Some(it))
    }
    is_same(parts_of_a_day, value, text)
        || is_same(day_without_year, value, text)
        || has_the_country(value, text)
}

/// The digits before and after the point, so that "5" is "5.00", and "100" is not "1.00".
fn amount(text: &str) -> (String, String) {
    let Some(first) = text.find(char::is_numeric) else {
        return Default::default();
    };
    let before = &text[..first];
    // ".5", but not "Rs.500"
    let is_part = before
        .strip_suffix(['.', ','])
        .is_some_and(|before| !before.ends_with(char::is_alphanumeric));
    let text = text[first..].trim_end_matches(|it: char| !it.is_numeric());
    let digits = |text: &str| text.chars().filter(|it| it.is_numeric()).collect();
    let part = |text: &str| digits(text.trim_end_matches('0'));
    if is_part {
        return ("0".into(), part(text));
    }
    let point = text.rfind(['.', ',']).filter(|&at| {
        let is_alone = text.matches(&text[at..=at]).count() == 1;
        is_alone && (matches!(text.len() - at - 1, 1 | 2) || &text[..at] == "0")
    });
    match point {
        Some(at) => (digits(&text[..at]), part(&text[at..])),
        None => (digits(text), String::new()),
    }
}

/// "5550102030" as "+1 555 010 2030".
fn has_the_country(value: &str, text: &str) -> bool {
    const PHONE: usize = 7;
    const COUNTRY: usize = 3;
    let digits = |text: &str| -> String { text.chars().filter(char::is_ascii_digit).collect() };
    let (there, wanted) = (digits(value), digits(text));
    value.trim_start().starts_with('+')
        && !text.contains(char::is_alphabetic)
        && wanted.len() >= PHONE
        && there.len() <= wanted.len() + COUNTRY
        && there.ends_with(&wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_another_one_only_if_nothing_else_belonged_into_the_field() {
        assert!(!took_all("9:30 PM", "9:30", true));
        // "PM" stood there before.
        assert!(took_all("9:30 PM", "9:30", false));
    }

    #[test]
    fn a_lost_minus_or_point_is_seen() {
        for (value, text) in [
            ("250", "-250"),
            ("250", "\u{2212}250"),
            ("-250", "250"),
            ("5", ".5"),
            ("5", "-.5"),
            ("$250.00", "-250"),
            ("1234", "01234"),
        ] {
            assert!(!took_all(value, text, true), "{text} as {value}");
        }
        for (value, text) in [
            ("-$250.00", "-250"),
            ("$-250.00", "-250"),
            ("(250.00)", "-250"),
            ("\u{2212}250", "-250"),
            ("0.5", ".5"),
            ("0,50", ".5"),
            ("0.50", "0.5"),
            ("98765-43210", "9876543210"),
            ("(98765) 43210", "9876543210"),
            ("9876543210", "98765-43210"),
            ("+91 98765 43210", "9876543210"),
            ("250-", "250"),
        ] {
            assert!(took_all(value, text, true), "{text} as {value}");
        }
    }

    /// The leave from the 5th of January is not the one a year ago.
    #[test]
    fn a_year_that_nobody_wrote_is_seen() {
        for text in ["5 Jan", "Jan 5", "5 January", "January 5", "Mon, 5 Jan"] {
            assert!(!took_all("5 Jan 2026", text, true), "{text}");
        }
        assert!(!took_all("Monday, January 5, 2026", "January 5", true));
        assert!(took_all("5 Jan 2026", "5 Jan 2026", true));
        assert!(took_all("Jan 5", "5 Jan", true));
        // No days at all
        assert!(took_all("May 5 Club 2026", "May 5", true));
        assert!(took_all("Mars 3", "Mars", true));
    }

    /// The column shows no cents, or days the way they are written elsewhere.
    #[test]
    fn a_cell_shows_a_value_in_its_own_way() {
        for (value, text) in [
            ("1,235", "1234.56"),
            ("$1,235", "1234.56"),
            ("\u{20b9}1,235", "1234.56"),
            ("1.235", "1234.56"),
            ("1.235 \u{20ac}", "1234,56"),
            ("1,235", "$1,234.56"),
            ("1,23,457", "123456.78"),
            ("AED 1,235", "1234.56"),
            ("($1,235)", "-1234.56"),
            ("-1,235", "-1234.56"),
            ("1.235", "1.2349"),
            ("3/5/2027", "2027-03-05"),
            ("05-03-2027", "2027-03-05"),
            ("5.3.2027", "March 5, 2027"),
            ("3/5/27", "2027-03-05"),
            ("5-Jan", "January 5"),
        ] {
            assert!(cell_took(value, text), "{text} as {value}");
        }
        for (value, text) in [
            ("125", "1250"),
            ("1,234", "12345"),
            ("1,235", "-1234.56"),
            ("$1,236", "1234.56"),
            ("13", "12.4"),
            ("4/5/2027", "2027-03-05"),
            ("3/5/2026", "2027-03-05"),
            ("6-Jan", "January 5"),
            ("5-Feb", "January 5"),
            ("5-Mar", "3-4"),
            ("3/5/2027", "03/05/2027 and more"),
        ] {
            assert!(!cell_took(value, text), "{text} as {value}");
        }
    }
}
