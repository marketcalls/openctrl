//! What is said about the file of a presentation in Hindi and Tamil: that it is not to be opened, that it is open, and that the old one
//! is to stay as it is.

use super::super::orders::{DO_NOT, NOT, NOT_NEEDED};
use super::super::{ENGLISH_OPEN, is};
use super::words::IT;
use super::{is_a_slide, is_slides, plain};
use crate::spoken::plain_words;

/// How a word for "open" begins, in every form of it
const OPENS: &[&str] = &[
    "खोल",
    "खुल",
    "khol",
    "khul",
    "திறக்",
    "திறந்",
    "thirakk",
    "thirand",
];
/// Before a whole sentence of its own
const BUT: &[&str] = &[
    "पर",
    "लेकिन",
    "मगर",
    "और",
    "par",
    "lekin",
    "magar",
    "aur",
    "ஆனா",
    "ஆனால்",
    "aana",
    "aanaal",
];
const FILE: &[&str] = &["फाइल", "file", "ஃபைல்", "பைல்", "ஃபைலை", "பைலை"];
/// "Nobody could open it"
const COULD_NOT: &[&str] = &[
    "வில்லை",
    "வில்ல",
    "க்கல",
    "யல",
    "யலை",
    "villai",
    "kkala",
    "yala",
];

/// The one that is there already
const OLD: &[&str] = &[
    "पुरानी",
    "पुराना",
    "पुराने",
    "purani",
    "purana",
    "purane",
    "ओरिजिनल",
    "original",
    "பழைய",
    "பழசு",
    "பழசை",
    "pazhaya",
    "palaya",
    "pazhasu",
    "ஒரிஜினல்",
];
/// Not "the old title"
const ONE: &[&str] = &[
    "वाली",
    "वाला",
    "वाले",
    "wali",
    "wala",
    "को",
    "ko",
    "version",
    "वर्जन",
    "ஐ",
    "ah",
];
/// How the words begin that say that it stays
const STAYS: &[&str] = &[
    "रहने",
    "रहे",
    "रखो",
    "रखना",
    "रखें",
    "rehne",
    "rahne",
    "rakh",
    "वैसी",
    "वैसा",
    "waisi",
    "waisa",
    "அப்படியே",
    "இருக்கட்டும்",
    "வச்சு",
    "வைத்து",
    "appadiye",
    "irukkattum",
    "vachu",
];
/// And those for a change, if nobody is to make one
const CHANGES: &[&str] = &[
    "बदल",
    "छेड",
    "छू",
    "badal",
    "chhed",
    "chhu",
    "மாத்",
    "மாற்",
    "தொட",
    "maath",
    "maatr",
    "thoda",
];
const NEW: &[&str] = &[
    "नए",
    "नये",
    "नई",
    "नयी",
    "अलग",
    "दूसरे",
    "दूसरी",
    "naye",
    "nayi",
    "alag",
    "dusre",
    "dusri",
    "புது",
    "புதிய",
    "புதுசா",
    "வேற",
    "pudhu",
    "puthu",
    "vera",
];
const NAME: &[&str] = &[
    "नाम",
    "naam",
    "name",
    "பேர்",
    "பெயர்",
    "பேருல",
    "பெயரில்",
    "peru",
    "peyar",
];
const COPY: &[&str] = &["कॉपी", "कापी", "copy", "காப்பி", "காபி"];

fn begins(list: &[&str], word: &str) -> bool {
    list.iter().any(|begin| word.starts_with(begin))
}

fn says_no(word: &str) -> bool {
    let ends = |list: &[&str]| list.iter().any(|end| word.ends_with(end));
    is(NOT, word) || is(NOT_NEEDED, word) || ends(DO_NOT) || ends(COULD_NOT)
}

fn all_plain(words: &[String]) -> Vec<String> {
    words.iter().map(|it| plain(it)).collect()
}

/// "खोलना मत", "திறக்க வேண்டாம்", "open mat karna". Not "मेल मत खोलो", which is about something else.
pub(crate) fn stays_closed(part: &[String]) -> bool {
    const NEAR: usize = 3;
    let words = all_plain(part);
    let is_open = |word: &str| begins(OPENS, word) || is(ENGLISH_OPEN, word);
    (0..words.len()).any(|at| {
        if !is_open(&words[at]) {
            return false;
        }
        let is_denied_before = at > 0 && is(NOT, &words[at - 1]);
        let behind = words[at..].iter().take(NEAR);
        let is_denied = is_denied_before || behind.clone().any(|word| says_no(word));
        let first = if is_denied_before { at - 1 } else { at };
        let before = words[..first]
            .iter()
            .rev()
            .find(|word| *word != "को" && *word != "ko");
        let is_about_it = before
            .is_none_or(|word| is(BUT, word) || is(IT, word) || is(FILE, word) || is_slides(word));
        is_denied && is_about_it
    })
}

/// "प्रेजेंटेशन खुल गई है", "பிரசன்டேஷன் திறந்திருக்கு". Not if it says that nobody could open it.
pub(crate) fn says_it_is_open(words: &[String]) -> bool {
    let words = all_plain(words);
    words.iter().any(|word| begins(OPENS, word)) && !denies_something(&words)
}

/// "नहीं", "முடியல": for a sentence in Latin letters as well, such as "open panna mudiyala".
pub(crate) fn denies_something(words: &[String]) -> bool {
    words.iter().any(|word| says_no(&plain(word)))
}

/// "पुरानी फाइल वैसी ही रहने दो", "नई फाइल में सेव करो", "பழைய ஃபைல் அப்படியே இருக்கட்டும்"
pub(crate) fn keeps_the_old_one(text: &str) -> bool {
    let words: Vec<_> = plain_words(text).iter().map(|it| plain(it)).collect();
    let is_file = |word: &str| is(FILE, word) || is_slides(word);
    let is_left = |at: usize| {
        let rest = &words[at + 1..];
        let names_it = rest
            .first()
            .is_none_or(|word| is(ONE, word) || is_file(word) || begins(STAYS, word));
        let stays = || rest.iter().any(|word| begins(STAYS, word));
        let is_not_to_change = || {
            let changes = rest.iter().any(|word| begins(CHANGES, word));
            changes && rest.iter().any(|word| says_no(word))
        };
        is(OLD, &words[at]) && names_it && (stays() || is_not_to_change())
    };
    let is_new = |pair: &[String]| is(NEW, &pair[0]) && (is(NAME, &pair[1]) || is(FILE, &pair[1]));
    (0..words.len()).any(is_left)
        || words.windows(2).any(is_new)
        || words.iter().any(|word| is(COPY, word)) && !words.iter().any(|word| is_a_slide(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_does_not_want_it_open_says_so() {
        for (text, expected) in [
            ("पर खोलना मत", true),
            ("उसे मत खोलना", true),
            ("चाय पर प्रेजेंटेशन बनाओ पर खोलना मत", true),
            ("open mat karna", true),
            ("फाइल को मत खोलो", true),
            ("ஆனா திறக்க வேண்டாம்", true),
            ("aana open panna vendam", true),
            ("மறுபடி திறக்காதே", false),
            ("मेरा मेल मत खोलो", false),
            ("और खोलो", false),
            ("பிரசன்டேஷனை திற", false),
        ] {
            assert_eq!(stays_closed(&plain_words(text)), expected, "{text}");
        }
    }

    #[test]
    fn two_files_are_told_from_one() {
        for (text, expected) in [
            ("पुरानी फाइल वैसी ही रहने दो", true),
            ("पर पुरानी वाली मत बदलो", true),
            ("नए नाम से सेव करो", true),
            ("एक कॉपी बनाओ", true),
            ("purani file ko rehne do", true),
            ("பழைய ஃபைல் அப்படியே இருக்கட்டும்", true),
            ("புது ஃபைல் ல save பண்ணு", true),
            ("पुरानी प्रेजेंटेशन की स्लाइड 1 का शीर्षक छोटा करो", false),
            ("पुराना शीर्षक रहने दो", false),
            ("नई स्लाइड जोड़ो", false),
            ("स्लाइड 2 की कॉपी बनाओ", false),
            ("பழைய தலைப்பை மாத்து", false),
        ] {
            assert_eq!(keeps_the_old_one(text), expected, "{text}");
        }
    }
}
