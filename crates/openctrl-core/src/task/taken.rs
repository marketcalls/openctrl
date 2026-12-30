//! Whether a field holds what was written into it. A field may write a number, a time or a day its own way, complete a name, or
//! be empty again, because a message was sent. Everything else is something for the AI to look at.

use crate::moment::{Moment, parts_of_a_day};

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
    if is_whole && means_the_same(value, text) {
        return true;
    }
    let text = text.trim_start_matches("https://");
    let text = text.trim_start_matches("http://");
    if is_whole && text.contains(char::is_numeric) && !text.contains(char::is_alphabetic) {
        return amount(value) == amount(text);
    }
    letters(value).contains(&letters(text))
}

/// The same for a cell of a sheet, which can show less of a number than it holds: "3.14" for 3.14159, "5%" for 0.05.
pub(super) fn cell_took(value: &str, text: &str) -> bool {
    let value = value.trim();
    // Too narrow to show it
    let is_covered = !value.is_empty() && value.bytes().all(|it| it == b'#');
    is_covered || took_all(value, text, true) || is_rounded(value, text)
}

fn is_rounded(value: &str, text: &str) -> bool {
    let (Some((shown, step)), Some((typed, _))) = (number(value), number(text)) else {
        return false;
    };
    // "1234" for "01234" is another text.
    let is_a_text = text.starts_with('0') && !text.starts_with(['.', ',']);
    let is_a_text = is_a_text && text[1..].starts_with(|it: char| it.is_ascii_digit());
    !is_a_text && (shown - typed).abs() <= step * 0.5 * (1.0 + 1e-9)
}

/// A number with a point or a comma, and how much its last digit is worth. Nothing for "10. Mai" and "4-Mar".
fn number(text: &str) -> Option<(f64, f64)> {
    let text = text.trim();
    let (text, hundredth) = match text.strip_suffix('%') {
        Some(text) => (text.trim_end(), 0.01),
        None => (text, 1.0),
    };
    let (digits, power) = match text.split_once(['E', 'e']) {
        Some((digits, power)) => (digits, power.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let sign = if digits.starts_with(['-', '\u{2212}']) {
        -1.0
    } else {
        1.0
    };
    let digits = digits.trim_start_matches(['-', '\u{2212}', '+']);
    let is_number = |it: char| it.is_ascii_digit() || it == '.' || it == ',';
    if !digits.starts_with(is_number) || !digits.chars().all(is_number) {
        return None;
    }
    let point = digits.rfind(['.', ',']);
    // "1,234,567"
    let point = point.filter(|&at| digits.matches(&digits[at..=at]).count() == 1);
    let (whole, part) = point.map_or((digits, ""), |at| (&digits[..at], &digits[at + 1..]));
    let whole = whole.replace(['.', ','], "");
    let scale = 10_f64.powi(power) * hundredth;
    let number: f64 = format!("0{whole}.{part}0").parse().ok()?;
    let places = i32::try_from(part.len()).ok()?;
    Some((sign * number * scale, scale * 10_f64.powi(-places)))
}

fn letters(text: &str) -> String {
    let letters = text.chars().filter(|it| it.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

fn means_the_same(value: &str, text: &str) -> bool {
    fn is_same<T: PartialEq>(read: fn(&str) -> Option<T>, value: &str, text: &str) -> bool {
        read(text).is_some_and(|it| read(value) == Some(it))
    }
    is_same(parts_of_a_day, value, text) || has_the_country(value, text)
}

/// The digits before and after the point, so that "5" is "5.00", and "100" is not "1.00".
fn amount(text: &str) -> (String, String) {
    let text = text.trim_matches(|it: char| !it.is_numeric());
    let digits = |text: &str| text.chars().filter(|it| it.is_numeric()).collect();
    let point = text.rfind(['.', ',']).filter(|&at| {
        let is_alone = text.matches(&text[at..=at]).count() == 1;
        is_alone && matches!(text.len() - at - 1, 1 | 2)
    });
    match point {
        Some(at) => (
            digits(&text[..at]),
            digits(text[at..].trim_end_matches('0')),
        ),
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
}
