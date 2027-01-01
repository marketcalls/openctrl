//! "Write a story" in the languages of India, for requests that nobody translated.

use super::orders::{DO_NOT, NOT, NOT_NEEDED};
use super::{asks, is, write_or_do};
use crate::spoken::plain_words;

/// Only the beginning of a verb: "लिख दो" orders it, and "लिख रहा हूँ" does not.
const BEGUN: &[&str] = &["लिख", "likh"];
/// "Make it longer"
const LONGER: &[&str] = &[
    "लंबा",
    "लंबी",
    "लम्बा",
    "लम्बी",
    "lamba",
    "lambi",
    "நீளமா",
    "நீளமாக",
    "neelama",
];

/// Whether these words say to write something down, and not to leave it.
pub fn orders_a_text(text: &str) -> bool {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_no = |word: &&str| {
        is(NOT, word) || is(NOT_NEEDED, word) || DO_NOT.iter().any(|end| word.ends_with(end))
    };
    let writes = |words: &[&str]| write_or_do(words) == Some("write");
    let orders = words
        .windows(2)
        .any(|it| writes(it) && is(BEGUN, it[0]) || writes(&it[..1]) && !is(BEGUN, it[0]))
        || words.last().is_some_and(|it| writes(&[it]));
    let makes_it_longer = words.len() > 1
        && words.iter().any(|it| is(LONGER, it))
        && !asks::asks_for_something(&words);
    (orders || makes_it_longer) && !words.iter().any(is_no)
}
