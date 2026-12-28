//! What stands for a hidden value, such as `HIDDEN_CARD_1_KQXTBM`: a word that survives addresses, quotes and lists. The last
//! part is the mark of the task. Nobody else knows it, so no page can write a placeholder that counts.

use super::find::Kind;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::ops::Range;

const BEGIN: &str = "HIDDEN_";
const MARK: usize = 6;

/// No vowels, so that it never becomes a word.
const LETTERS: &[u8; 20] = b"BCDFGHJKLMNPQRSTVWXZ";

/// Another one for every task, from the random numbers that the system gives to every process.
pub fn new_mark() -> String {
    let mut number = RandomState::new().build_hasher().finish();
    let letters = (0..MARK).map(|_| {
        let letter = LETTERS[(number % 20) as usize];
        number /= 20;
        char::from(letter)
    });
    letters.collect()
}

pub fn write(kind: Kind, number: usize, mark: &str) -> String {
    format!("{BEGIN}{}_{number}_{mark}", kind.name())
}

/// Something in a text that is a placeholder or looks like one.
pub struct Lookalike {
    pub place: Range<usize>,
    /// If it has the mark of this task.
    pub number: Option<(Kind, usize)>,
}

pub fn all(text: &str, mark: &str) -> Vec<Lookalike> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(underscore) = bytes[at..].iter().position(|b| *b == b'_') {
        at += underscore + 1;
        let Some(start) = at.checked_sub(BEGIN.len()) else {
            continue;
        };
        if bytes[start..at].eq_ignore_ascii_case(BEGIN.as_bytes())
            && let Some(lookalike) = read(bytes, start, at, mark)
        {
            at = lookalike.place.end;
            found.push(lookalike);
        }
    }
    found
}

fn read(bytes: &[u8], start: usize, name: usize, mark: &str) -> Option<Lookalike> {
    let run = |from: usize, limit: usize, fits: fn(&u8) -> bool| {
        from + bytes[from..]
            .iter()
            .take(limit)
            .take_while(|b| fits(b))
            .count()
    };
    let name_end = run(name, 10, u8::is_ascii_alphabetic);
    let kind = Kind::named(&bytes[name..name_end])?;
    let digits = name_end + 1;
    let digits_end = run(digits.min(bytes.len()), 9, u8::is_ascii_digit);
    if bytes.get(name_end) != Some(&b'_') || digits_end <= digits {
        return None;
    }
    let mut end = digits_end;
    let mut number = None;
    if bytes.get(digits_end) == Some(&b'_') {
        end = run(digits_end + 1, MARK, u8::is_ascii_alphabetic);
        if bytes[digits_end + 1..end].eq_ignore_ascii_case(mark.as_bytes()) {
            let digits = std::str::from_utf8(&bytes[digits..digits_end]).ok()?;
            number = Some((kind, digits.parse().ok()?));
        }
    }
    Some(Lookalike {
        place: start..end,
        number,
    })
}

/// Whether anything is left of a placeholder that was not repeated exactly.
pub fn is_broken(text: &str, mark: &str) -> bool {
    let has_mark = text
        .as_bytes()
        .windows(MARK)
        .any(|part| part.eq_ignore_ascii_case(mark.as_bytes()));
    has_mark || !all(text, mark).is_empty()
}
