//! Numbers with check digits, and forms that count because the text says what they are.

use super::find::{Found, Kind, Known};
use super::reader::{Reader, is_digit, is_letter_or_digit, is_wordy};
use super::words::Mentioned;
use std::ops::Range;

/// Digits that fit into a `u64`, and into every card.
pub const LONGEST: usize = 19;

pub fn find(r: Reader, known: &Known, mentioned: &Mentioned, found: &mut Vec<Found>) {
    let mut chain = Vec::new();
    let mut at = 0;
    while let Some(start) = (at..r.bytes.len()).find(|at| is_digit(&r, *at)) {
        chain.clear();
        let mut group = start..r.run(start, usize::MAX, is_digit);
        while let Some(next) = next_group(r, &group) {
            chain.push(std::mem::replace(&mut group, next));
        }
        at = group.end;
        bot_token(r, &group, found);
        chain.push(group);
        in_chain(r, &chain, known, mentioned, found);
    }
    with_letters(r, mentioned, found);
}

/// Digits that go on after a space, a dash or a line break. After a dot only in groups of four, because else it is a fraction.
fn next_group(r: Reader, group: &Range<usize>) -> Option<Range<usize>> {
    let mut start = group.end;
    let (mut dashes, mut breaks) = (0, 0);
    while start < group.end + 4 && !is_digit(&r, start) {
        match r.at(start) {
            b' ' | b'\r' => {}
            b'-' => dashes += 1,
            b'\n' => breaks += 1,
            b'.' if group.len() == 4 && start == group.end => dashes += 4,
            _ => return None,
        }
        start += 1;
    }
    let end = r.run(start, usize::MAX, is_digit);
    let dot = dashes == 4 && start == group.end + 1 && end == start + 4;
    (end > start && breaks < 2 && (dashes < 2 || dot)).then_some(start..end)
}

/// Every number that some neighbouring groups form together, first within a line, then across a line break.
fn in_chain(
    r: Reader,
    chain: &[Range<usize>],
    known: &Known,
    mentioned: &Mentioned,
    found: &mut Vec<Found>,
) {
    let mut taken = vec![false; chain.len()];
    for breaks_allowed in 0..2 {
        let mut first = 0;
        while first < chain.len() {
            let last = longest_match(
                r,
                &chain[first..],
                &taken[first..],
                breaks_allowed,
                known,
                mentioned,
            );
            let Some((count, kind)) = last else {
                first += 1;
                continue;
            };
            let place = chain[first].start..chain[first + count - 1].end;
            if kind == Kind::Card {
                found.extend(check_after_card(r, place.end));
            }
            found.push(Found { place, kind });
            taken[first..first + count].fill(true);
            first += count;
        }
    }
}

/// "4111 1111 1111 1111 12/28 123": the code after the card and its date, although no word says what it is.
fn check_after_card(r: Reader, card: usize) -> Option<Found> {
    let space = |at: usize| {
        r.run(at, 3, |r, at| {
            matches!(r.at(at), b' ' | b',' | b'\n' | b'|')
        })
    };
    let mut start = space(card);
    let month = r.run(start, 2, is_digit);
    let year = r.run(month + 1, 4, is_digit);
    if month > start && matches!(r.at(month), b'/' | b'-') && year >= month + 3 {
        start = space(year);
    }
    let end = r.run(start, 5, is_digit);
    let is_check = start > card && (3..=4).contains(&(end - start)) && r.ends_word(end);
    let part_of_more =
        matches!(r.at(end), b'.' | b',' | b'/' | b':' | b'-' | b' ') && is_digit(&r, end + 1);
    (is_check && !part_of_more).then_some(Found {
        place: start..end,
        kind: Kind::Code,
    })
}

/// How many groups from the first one on form a private number.
fn longest_match(
    r: Reader,
    chain: &[Range<usize>],
    taken: &[bool],
    breaks_allowed: usize,
    known: &Known,
    mentioned: &Mentioned,
) -> Option<(usize, Kind)> {
    let (mut length, mut number, mut breaks) = (0, 0_u64, 0);
    let whole = chain.len();
    let mut best: Option<(u8, usize, Kind)> = None;
    for (index, group) in chain.iter().enumerate() {
        length += group.len();
        if index > 0 && r.bytes[chain[index - 1].end..group.start].contains(&b'\n') {
            breaks += 1;
        }
        if length > LONGEST || breaks > breaks_allowed || taken[index] {
            break;
        }
        for digit in &r.bytes[group.clone()] {
            number = number * 10 + u64::from(digit - b'0');
        }
        let groups = &chain[..=index];
        if !stands_alone(r, groups) {
            continue;
        }
        let candidate =
            if is_card(length, number) && is_grouped(groups, breaks, groups.len() == whole) {
                // The most common length first: what follows may be the date or the security code.
                Some((if length == 16 { 3 } else { 2 }, Kind::Card))
            } else if (mentioned.aadhaar && is_aadhaar(r, groups, number, breaks))
                || (mentioned.social && is_social(groups, number))
            {
                Some((2, Kind::Id))
            } else {
                known.number(length, number).map(|kind| (1, kind))
            };
        if let Some((rank, kind)) = candidate
            && best.is_none_or(|best| rank >= best.0)
        {
            best = Some((rank, index + 1, kind));
        }
    }
    best.map(|(_, count, kind)| (count, kind))
}

/// Not a fraction, and not a part of a longer name. Letters alone may touch it, such as the name of the card.
fn stands_alone(r: Reader, groups: &[Range<usize>]) -> bool {
    let (start, end) = (groups[0].start, groups[groups.len() - 1].end);
    let fraction = r.before(start) == b'.' && start > 1 && is_digit(&r, start - 2);
    let goes_on =
        r.at(end) == b'.' && is_digit(&r, end + 1) && r.at(end + 5) != b'.' && groups.len() == 1;
    let letters_before = (1..=20)
        .take_while(|back| *back <= start && is_letter_or_digit(&r, start - back))
        .count();
    let word = &r.bytes[start - letters_before..start];
    let word_after = &r.bytes[end..r.run(end, 20, is_letter_or_digit)];
    let only_letters = word.iter().chain(word_after).all(u8::is_ascii_alphabetic);
    !fraction && !goes_on && only_letters
}

/// The beginnings and lengths that card companies use. A number of another kind passes the check digit in one case of ten.
fn is_card(length: usize, number: u64) -> bool {
    if !(14..=LONGEST).contains(&length) {
        return false;
    }
    let begins = match number / 10_u64.pow(length as u32 - 4) {
        3400..=3499 | 3700..=3799 => length == 15,
        3000..=3059 | 3095 | 3600..=3699 | 3800..=3999 => length == 14,
        4000..=4999 => length == 16 || length == 19,
        6200..=6299 | 5018 | 5020 | 5038 | 5893 | 6304 | 6759 | 6761..=6763 => length >= 16,
        2200..=2204
        | 2221..=2720
        | 3528..=3589
        | 5000..=5899
        | 6000..=6999
        | 8100..=8299
        | 9792 => length == 16,
        _ => false,
    };
    begins && has_card_check_digit(number)
}

fn has_card_check_digit(mut number: u64) -> bool {
    let mut sum = 0;
    let mut doubled = false;
    while number > 0 {
        let digit = number % 10 * if doubled { 2 } else { 1 };
        sum += digit / 10 + digit % 10;
        doubled = !doubled;
        number /= 10;
    }
    sum % 10 == 0
}

/// As people write one number, and not as several numbers happen to stand next to each other. `alone` if no others follow.
fn is_grouped(groups: &[Range<usize>], breaks: usize, alone: bool) -> bool {
    let (last, others) = (groups[groups.len() - 1].len(), &groups[..groups.len() - 1]);
    let size = groups[0].len();
    let regular = last <= size
        && others.iter().all(|group| group.len() == size)
        && (size > 3 || (size == 1 && alone));
    groups.len() <= 3 || regular || (breaks > 0 && groups.len() <= 8)
}

fn is_aadhaar(r: Reader, groups: &[Range<usize>], number: u64, breaks: usize) -> bool {
    let fours = groups.len() == 3 && groups.iter().all(|group| group.len() == 4);
    (200_000_000_000..1_000_000_000_000).contains(&number)
        && (groups.len() == 1 || fours || breaks > 0)
        && r.before(groups[0].start) != b'+'
        && has_aadhaar_check_digit(number)
}

/// The method of Verhoeff: a table for the symmetries of a pentagon, and one that moves the digits.
fn has_aadhaar_check_digit(mut number: u64) -> bool {
    const MOVE: [[u8; 10]; 8] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 5, 7, 6, 2, 8, 3, 0, 9, 4],
        [5, 8, 0, 3, 7, 9, 6, 1, 4, 2],
        [8, 9, 1, 6, 0, 4, 3, 5, 2, 7],
        [9, 4, 5, 3, 1, 2, 6, 8, 7, 0],
        [4, 2, 8, 6, 5, 7, 3, 9, 0, 1],
        [2, 7, 9, 3, 8, 0, 6, 4, 1, 5],
        [7, 0, 4, 6, 9, 1, 3, 2, 5, 8],
    ];
    let combine = |a: u8, b: u8| match (a < 5, b < 5) {
        (true, true) => (a + b) % 5,
        (true, false) => 5 + (a + b) % 5,
        (false, true) => 5 + (a + 5 - b) % 5,
        (false, false) => (a + 5 - b) % 5,
    };
    let mut check = 0;
    let mut place = 0;
    while number > 0 {
        check = combine(check, MOVE[place % 8][(number % 10) as usize]);
        number /= 10;
        place += 1;
    }
    check == 0
}

/// Three, two and four digits. Some numbers are never given out.
fn is_social(groups: &[Range<usize>], number: u64) -> bool {
    let area = number / 1_000_000;
    groups.iter().map(ExactSizeIterator::len).eq([3, 2, 4])
        && area != 0
        && area != 666
        && area < 900
        && number / 10_000 % 100 != 0
        && number % 10_000 != 0
}

/// Of a chat bot: its number, a colon, and a key.
fn bot_token(r: Reader, group: &Range<usize>, found: &mut Vec<Found>) {
    let key = group.end + 1;
    if (8..=10).contains(&group.len()) && r.at(group.end) == b':' && r.begins_word(group.start) {
        let end = r.run(key, 64, |r, at| {
            is_letter_or_digit(r, at) || matches!(r.at(at), b'_' | b'-')
        });
        if end >= key + 30 && !is_wordy(&r.text[key..end]) {
            found.push(Found {
                place: group.start..end,
                kind: Kind::Key,
            });
        }
    }
}

/// Bank accounts by their check digits. Tax numbers, bank branches and payment names if the text mentions such a thing at all.
fn with_letters(r: Reader, mentioned: &Mentioned, found: &mut Vec<Found>) {
    for at in 0..r.bytes.len() {
        let kind = match r.bytes[at] {
            b'@' => {
                payment_name(r, at, mentioned.upi, found);
                continue;
            }
            b if !b.is_ascii_alphabetic() || !r.begins_word(at) => continue,
            _ if is_digit(&r, at + 2) => iban(r, at, true).map(|end| (end, Kind::Account)),
            _ if mentioned.pan && is_pan(r, at) => Some((at + 10, Kind::Id)),
            _ if mentioned.ifsc && is_ifsc(r, at) => Some((at + 11, Kind::Account)),
            _ => None,
        };
        if let Some((end, kind)) = kind {
            found.push(Found {
                place: at..end,
                kind,
            });
        }
    }
}

/// How long the account numbers of every country are.
const IBANS: [&str; 90] = [
    "AD24", "AE23", "AL28", "AT20", "AZ28", "BA20", "BE16", "BG22", "BH22", "BI27", "BR29", "BY28",
    "CH21", "CR22", "CY28", "CZ24", "DE22", "DJ27", "DK18", "DO28", "EE20", "EG29", "ES24", "FI18",
    "FK18", "FO18", "FR27", "GB22", "GE22", "GI23", "GL18", "GR27", "GT28", "HN28", "HR21", "HU28",
    "IE22", "IL23", "IQ23", "IS26", "IT27", "JO30", "KW30", "KZ20", "LB28", "LC32", "LI21", "LT20",
    "LU20", "LV21", "LY25", "MC27", "MD24", "ME22", "MK19", "MN20", "MR27", "MT31", "MU30", "NI28",
    "NL18", "NO15", "OM23", "PK24", "PL28", "PS29", "PT25", "QA29", "RO24", "RS22", "RU33", "SA24",
    "SC31", "SD18", "SE24", "SI19", "SK24", "SM27", "SO23", "ST25", "SV28", "TL23", "TN24", "TR26",
    "UA29", "VA22", "VG24", "XK20", "YE30", "HK16",
];

/// The end of the account number that begins here. `check` is off where the text says that it is one: people make mistakes, and
/// the number is still theirs.
pub fn iban(r: Reader, start: usize, check: bool) -> Option<usize> {
    if !is_digit(&r, start + 2) || !is_digit(&r, start + 3) {
        return None;
    }
    let country = r.bytes[start..start + 2].to_ascii_uppercase();
    let length = IBANS
        .iter()
        .find(|entry| entry.as_bytes()[..2] == country)?[2..]
        .parse()
        .ok()?;
    let mut characters = Vec::with_capacity(length);
    let mut at = start;
    while characters.len() < length {
        let next = r.run(at, 3, |r, at| {
            matches!(r.at(at), b' ' | b'-' | b'\n' | b'\r')
        });
        let c = char::from(r.at(next));
        characters.push(c.to_digit(36)?);
        at = next + 1;
    }
    if !r.ends_word(at) || characters.iter().filter(|value| **value < 10).count() < 8 {
        return None;
    }
    characters.rotate_left(4);
    let rest = characters.iter().fold(0, |rest, value| {
        let shift = if *value < 10 { 10 } else { 100 };
        (rest * shift + value) % 97
    });
    (rest == 1 || !check).then_some(at)
}

/// Whether the word that begins here has this form: A is a letter, 9 a digit, 0 a zero, and * one of both.
fn has_form(r: Reader, start: usize, form: &str) -> bool {
    let fits = form.bytes().enumerate().all(|(index, wanted)| {
        let b = r.at(start + index);
        match wanted {
            b'A' => b.is_ascii_alphabetic(),
            b'9' => b.is_ascii_digit(),
            b'*' => b.is_ascii_alphanumeric(),
            _ => b == wanted,
        }
    });
    fits && r.ends_word(start + form.len())
}

/// The fourth letter says what kind of holder it is.
fn is_pan(r: Reader, start: usize) -> bool {
    b"ABCFGHJKLPT".contains(&r.at(start + 3).to_ascii_uppercase())
        && has_form(r, start, "AAAAA9999A")
}

/// With spaces in it, directly after the word for it.
pub fn pan_in_pieces(r: Reader, start: usize) -> Option<Range<usize>> {
    let mut letters = String::new();
    let mut at = start;
    while letters.len() < 10 {
        let next = if r.at(at) == b' ' { at + 1 } else { at };
        if !r.at(next).is_ascii_uppercase() && !is_digit(&r, next) {
            return None;
        }
        letters.push(char::from(r.at(next)));
        at = next + 1;
    }
    (is_pan(Reader::new(&letters), 0) && r.ends_word(at)).then_some(start..at)
}

fn is_ifsc(r: Reader, start: usize) -> bool {
    has_form(r, start, "AAAA0******")
}

/// `name@bank`, without the dot that every mail address has.
fn payment_name(r: Reader, sign: usize, mentioned: bool, found: &mut Vec<Found>) {
    let in_name =
        |r: &Reader, at: usize| is_letter_or_digit(r, at) || matches!(r.at(at), b'.' | b'_' | b'-');
    let length = (1..=64)
        .take_while(|back| *back <= sign && in_name(&r, sign - back))
        .count();
    let end = r.run(sign + 1, 64, is_letter_or_digit);
    let is_mail = matches!(r.at(end), b'.' | b'-') && !r.ends_word(end + 1);
    let general = r.bytes[sign + 1..end].eq_ignore_ascii_case(b"upi");
    if length >= 2 && end >= sign + 3 && !is_mail && r.at(end) != b'@' && (mentioned || general) {
        found.push(Found {
            place: sign - length..end,
            kind: Kind::Account,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_wrong_digit_or_two_swapped_ones_fail_the_check_of_an_aadhaar_number() {
        for number in [
            999_941_057_058,
            999_971_658_847,
            999_933_119_405,
            999_955_183_433,
        ] {
            assert!(has_aadhaar_check_digit(number));
            for place in 0..12 {
                let digit = 10_u64.pow(place);
                let (this, next) = (number / digit % 10, number / digit / 10 % 10);
                for other in (0..10).filter(|other| *other != this) {
                    assert!(!has_aadhaar_check_digit(
                        number - this * digit + other * digit
                    ));
                }
                if this != next && place < 11 {
                    let swapped = number - this * digit - next * digit * 10
                        + next * digit
                        + this * digit * 10;
                    assert!(!has_aadhaar_check_digit(swapped));
                }
            }
        }
    }
}
