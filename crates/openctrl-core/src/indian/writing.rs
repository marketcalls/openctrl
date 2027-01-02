//! "Write a story" in the languages of India, for requests that nobody translated.

use super::orders::{DO_NOT, NOT, NOT_NEEDED};
use super::{asks, does, is, only_says_write};
use crate::spoken::plain_words;

/// Only the beginning of a verb: "लिख दो" orders it, and "लिख रहा हूँ" does not.
const BEGUN: &[&str] = &["लिख", "likh"];
/// "Longer", but also "a long …"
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
const MAKES: &[&str] = &[
    "बनाओ",
    "बनाइए",
    "बना",
    "banao",
    "banaiye",
    "bana",
    "ஆக்கு",
    "ஆக்குங்க",
    "மாத்து",
    "மாற்று",
    "aakku",
];
/// To tell a story, so that they hear it.
const TELLS_IT: &[&str] = &[
    "सुनाओ",
    "सुनाइए",
    "सुनाएं",
    "सुनाएँ",
    "सुनाना",
    "सुना",
    "sunao",
    "sunaiye",
    "sunana",
    "suna",
];

/// "एक चुटकुला सुनाओ"
pub fn tells_a_text(text: &str) -> bool {
    plain_words(text).iter().any(|it| is(TELLS_IT, it))
}

/// Whether these words say to write something down, and not to leave it or only to tell it.
pub fn orders_a_text(text: &str) -> bool {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_to_hear = tells_a_text(text) && !asks::names_a_document(&words);
    (writes(&words) || makes_longer(&words)) && !is_to_hear && !refuses(&words)
}

/// A letter, a mail, a message or a diary. In Tamil the words grow at their end.
pub(crate) fn names_a_letter(words: &[&str]) -> bool {
    const LETTERS: &[&str] = &[
        "चिट्ठी",
        "चिठ्ठी",
        "पत्र",
        "खत",
        "ख़त",
        "लेटर",
        "मेल",
        "ईमेल",
        "मैसेज",
        "मेसेज",
        "संदेश",
        "डायरी",
        "chitthi",
        "chitti",
        "letter",
        "mail",
        "email",
        "message",
        "diary",
    ];
    const TAMIL: &[&str] = &[
        "லெட்டர",
        "கடித",
        "மெயில",
        "ஈமெயில",
        "இமெயில",
        "மெசேஜ",
        "செய்தி",
        "டைரி",
        "டயரி",
    ];
    /// "Mail address लिखो" writes these two words.
    const ADDRESS: &[&str] = &[
        "address",
        "एड्रेस",
        "id",
        "आईडी",
        "अड्रेस",
        "அட்ரஸ்",
        "முகவரி",
        "ஐடி",
    ];
    words.iter().enumerate().any(|(at, word)| {
        let is_letter = is(LETTERS, word) || TAMIL.iter().any(|begin| word.starts_with(begin));
        is_letter && !words.get(at + 1).is_some_and(|next| is(ADDRESS, next))
    })
}

/// "इसे लंबा करो": whether they are about a text that is there already, and do not say where.
pub fn changes_a_text(text: &str) -> bool {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    makes_longer(&words) && !writes(&words) && !asks::names_a_document(&words) && !refuses(&words)
}

fn writes(words: &[&str]) -> bool {
    let writes_here = |it: &[&str]| {
        only_says_write(it) && is(BEGUN, it[0]) || only_says_write(&it[..1]) && !is(BEGUN, it[0])
    };
    let is_last = |it: &&str| only_says_write(&[it]);
    words.windows(2).any(writes_here) || words.last().is_some_and(is_last)
}

/// "कहानी लंबी कर दो" and "एक लंबी कहानी बना दो". Whoever says "लंबी कहानी सुनाओ" wants to hear one.
fn makes_longer(words: &[&str]) -> bool {
    let does_so = |it: &[&str]| is(LONGER, it[0]) && (does(it[1]) || is(MAKES, it[1]));
    let has = |list: &[&str]| words.iter().any(|it| is(list, it));
    (words.windows(2).any(does_so) || has(LONGER) && has(MAKES)) && !asks::asks_for_something(words)
}

fn refuses(words: &[&str]) -> bool {
    let is_no = |word: &&str| {
        is(NOT, word) || is(NOT_NEEDED, word) || DO_NOT.iter().any(|end| word.ends_with(end))
    };
    words.iter().any(is_no)
}
