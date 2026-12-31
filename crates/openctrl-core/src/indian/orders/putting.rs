//! "Call podu", "phone laga do": people put a call or a message instead of doing it. And "list-la irundhu sugar eduthudu": they take
//! something out of a list and mean that it is to go.

use super::super::is;
use super::{GIVE, NOT, Said, Word, english_verb};

/// What is put. "Order podu" as well, but nobody puts a delete.
const THINGS: &[&str] = &[
    "call", "phone", "message", "mail", "email", "text", "reply", "post", "order",
];
const PUT: &[&str] = &[
    "podu",
    "podunga",
    "pottudu",
    "போடு",
    "போடுங்க",
    "போட்டுடு",
    "lagao",
    "lagaiye",
    "लगाओ",
    "लगाइए",
    "daalo",
    "dalo",
    "डालो",
];
const PUT_AND_GIVE: &[&str] = &["laga", "लगा", "daal", "dal", "डाल"];

const FROM: &[&str] = &["irundhu", "irundu", "irunthu", "இருந்து", "se", "से"];
const FROM_AT_THE_END: &[&str] = &["லிருந்து", "lirundhu"];
/// Without one of them it can be a photo, or money from a machine.
const LISTS: &[&str] = &[
    "list",
    "cart",
    "group",
    "லிஸ்ட்",
    "கார்ட்",
    "குரூப்",
    "लिस्ट",
    "सूची",
    "कार्ट",
    "ग्रुप",
];
const TAKE: &[&str] = &[
    "eduthudu",
    "eduthudunga",
    "eduthuru",
    "எடுத்துடு",
    "எடுத்துடுங்க",
    "எடுத்துரு",
    "nikalo",
    "nikaalo",
    "निकालो",
];
const TAKE_AND_GIVE: &[&str] = &["nikal", "nikaal", "निकाल"];

const PUTTING: &[&str] = &["daalna", "dalna", "डालना", "lagana", "lagaana", "लगाना"];
const DO_NOT_PUT: &[&str] = &["podadh", "podath", "podaadh", "podaath", "போடாத"];

/// "Mat daalna" is a no to whatever was said before.
pub(super) fn is_put(word: &str) -> bool {
    is(PUT, word) || is(PUTTING, word)
}

/// "Podadhe"
pub(super) fn forbids(word: &str) -> bool {
    DO_NOT_PUT.iter().any(|begin| word.starts_with(begin))
}

pub(super) fn said(earlier: &[Word], words: &[&str]) -> Option<Said<'static>> {
    let order = |verb, length| Said {
        verb,
        is_no: false,
        length,
    };
    let puts = || {
        let verb = english_verb(words.first()?).filter(|verb| is(THINGS, verb))?;
        one_of(PUT, PUT_AND_GIVE, &words[1..]).map(|length| order(verb, length + 1))
    };
    let takes = || {
        let length = one_of(TAKE, TAKE_AND_GIVE, words)?;
        let is_no = earlier.last().is_some_and(|word| is(NOT, &word.plain));
        (!is_no && is_out_of_a_list(earlier)).then(|| order("remove", length))
    };
    puts().or_else(takes)
}

/// How many words say it: "lagao", "laga do".
fn one_of(alone: &[&str], with_give: &[&str], words: &[&str]) -> Option<usize> {
    match words {
        [word, ..] if is(alone, word) => Some(1),
        [word, give, ..] if is(with_give, word) && is(GIVE, give) => Some(2),
        _ => None,
    }
}

fn is_out_of_a_list(earlier: &[Word]) -> bool {
    let mut words = earlier.iter().map(|word| word.plain.as_str());
    let is_list = |word: &str| LISTS.iter().any(|list| word.starts_with(list));
    let is_from =
        |word: &str| is(FROM, word) || FROM_AT_THE_END.iter().any(|end| word.ends_with(end));
    let Some(list) = words.find(|word| is_list(word)) else {
        return false;
    };
    is_from(list) || words.any(is_from)
}
