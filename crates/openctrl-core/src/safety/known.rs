//! Names that are on no list of words, and that everybody knows all the same: signs, and the days of a calendar.

use super::names::{self, read};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sign {
    /// One more or one less
    Counts,
    Closes,
    /// An arrow. It turns a page or a month, and in a chat it sends.
    Points,
}

/// Nothing if there is more in the name than one sign.
pub(super) fn sign(name: &str) -> Option<Sign> {
    let mut letters = name
        .chars()
        .filter(|&c| !c.is_whitespace() && !names::is_invisible(c));
    let sign = match letters.next()? {
        '+' | '\u{ff0b}' | '\u{2795}' | '-' | '\u{2010}'..='\u{2014}' | '\u{2212}' | '\u{2796}' => {
            Sign::Counts
        }
        '\u{d7}' | '\u{2715}'..='\u{2718}' | '\u{2573}' | '\u{274c}' | '\u{2a09}' => Sign::Closes,
        '<'
        | '>'
        | '\u{ab}'
        | '\u{bb}'
        | '\u{2039}'
        | '\u{203a}'
        | '\u{2190}'..='\u{2193}'
        | '\u{27a4}'
        | '\u{25b2}'..='\u{25c5}'
        | '\u{276e}'
        | '\u{276f}'
        | '\u{27e8}'
        | '\u{27e9}' => Sign::Points,
        _ => return None,
    };
    letters.next().is_none().then_some(sign)
}

/// Whether a person sees nothing at all, or a letter that only the font of the page can draw.
pub(super) fn shows_nothing(name: &str) -> bool {
    let is_own = |c: char| matches!(c, '\u{e000}'..='\u{f8ff}');
    name.chars()
        .all(|c| c.is_whitespace() || names::is_invisible(c) || is_own(c))
}

/// What a button beside a field for searching is called, if it only searches: nothing, a magnifier or "Submit".
pub(super) fn only_searches(name: &str) -> bool {
    const SEARCHES: &str = "submit search searches go find for button icon start apply";
    let words = read(name).words;
    let is_glass = |c: char| matches!(c, '\u{1f50d}' | '\u{1f50e}' | '\u{2315}');
    match words.is_empty() {
        true => {
            let sign = name.replace(is_glass, "");
            shows_nothing(&sign) || self::sign(&sign) == Some(Sign::Points)
        }
        false => words.iter().all(|word| is_in(SEARCHES, word)),
    }
}

const MONTHS: &str = "january february march april may june july august september october november december \
                      jan feb mar apr jun jul aug sep sept oct nov dec";
const DAYS: &str =
    "monday tuesday wednesday thursday friday saturday sunday mon tue wed thu fri sat sun";

/// A day, a month or a year to choose, or the button for the next one. A number alone could be anything, so it counts only below
/// the name of a month.
pub(super) fn is_date<'a>(name: &str, mut around: impl Iterator<Item = &'a str>) -> bool {
    let words = read(name).words;
    if let [turn, what] = words.as_slice()
        && is_in("next previous", turn)
    {
        return is_in("month year week day", what);
    }
    is_day(&words) && (names_month_or_day(&words) || around.any(is_heading))
}

/// "10:30 AM", "9 pm" or "AM", also two of them with a dash between.
pub(super) fn is_time(name: &str) -> bool {
    const MOST: usize = 4;
    let halves = |word: &str| matches!(word, "am" | "pm");
    let name = name.trim().to_lowercase();
    let words: Vec<_> = name
        .split(|c: char| c.is_whitespace() || "-\u{2013}\u{2014}".contains(c))
        .filter(|word| !word.is_empty())
        .collect();
    let fits = |at: usize| {
        let half = ["am", "pm"]
            .iter()
            .find_map(|half| words[at].strip_suffix(half));
        let has_half = half.is_some() || words.get(at + 1).is_some_and(|next| halves(next));
        let number =
            |text: &str, most: u8| text.len() < 3 && text.parse().is_ok_and(|it: u8| it <= most);
        halves(words[at])
            || match half.unwrap_or(words[at]).split_once(':') {
                Some((hour, minute)) => number(hour, 23) && minute.len() == 2 && number(minute, 59),
                None => has_half && number(half.unwrap_or(words[at]), 12),
            }
    };
    (1..=MOST).contains(&words.len()) && (0..words.len()).all(fits)
}

/// The size, the color or the number of a thing in a shop. It orders nothing yet.
pub(super) fn is_choice_of_a_thing(name: &str) -> bool {
    const SIZES: &str = "xs s m l xl xxl xxxl small medium large";
    const COLORS: &str =
        "black white grey gray red blue green yellow orange pink purple brown beige navy";
    const COUNTED: &str = "size quantity qty uk us eu";
    const BESIDE: &str = "color colour extra dark light selected available";
    let words = read(name).words;
    let is_number = |word: &str| word.len() < 4 && word.bytes().all(|it| it.is_ascii_digit());
    let has = |list: &str| words.iter().any(|word| is_in(list, word));
    let has_number = words.iter().any(|word| is_number(word));
    let known = [SIZES, COLORS, COUNTED, BESIDE];
    words
        .iter()
        .all(|word| is_number(word) || known.iter().any(|list| is_in(list, word)))
        && (has(COUNTED) && (has_number || has(SIZES))
            || !has_number && (has(SIZES) || has(COLORS)))
}

fn is_day(words: &[String]) -> bool {
    const BESIDE: &str = "selected available today of the";
    let fits = |word: &String| is_name(word) || is_number(word) || is_in(BESIDE, word);
    !words.is_empty() && words.iter().all(fits)
}

/// Such as "March 2027" above the days.
fn is_heading(text: &str) -> bool {
    let words = read(text).words;
    is_day(&words) && names_month_or_day(&words)
}

fn names_month_or_day(words: &[String]) -> bool {
    words.iter().any(|word| is_name(word))
}

/// Of a month or a day
pub(super) fn is_name(word: &str) -> bool {
    is_in(MONTHS, word) || is_in(DAYS, word)
}

fn is_number(word: &str) -> bool {
    let day = ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|end| word.strip_suffix(end));
    let day = day.unwrap_or(word).parse().unwrap_or(0);
    (1..=31).contains(&day) || (1900..2200).contains(&day)
}

fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}
