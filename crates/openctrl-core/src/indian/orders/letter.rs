//! Whether the text of a letter tells its reader to do something: "report check karo", "रिपोर्ट देखिए". An order that follows it with
//! "and" can then be for the reader as well.

use super::super::{DOES, is};
use super::{DELETE, SEND, Word};

/// In Hindi, an order ends like this. In Latin letters, "o" is also the end of many a name.
const ENDS: &[&str] = &["ओ", "ो", "इए", "िए", "इये", "िये", "iye", "iyega", "o"];
/// With these it is one only where a sentence can end: "मुझे जाना है" tells nobody to go.
const ENDS_LAST: &[&str] = &["ना", "ें", "na", "ein", "en"];
/// The same as whole words. "दो" and "do" are also the number two.
const LAST: &[&str] = &[
    "दो", "दे", "लो", "ले", "कर", "do", "de", "lo", "le", "lena", "dena", "kar", "kardo", "karlo",
];
/// They only end like an order.
const NO_ORDERS: &[&str] = &[
    "को",
    "तो",
    "हो",
    "जो",
    "वो",
    "दो",
    "लो",
    "सो",
    "लिए",
    "इसलिए",
    "किसलिए",
    "चाहिए",
    "फोटो",
    "फ़ोटो",
    "वीडियो",
    "रेडियो",
    "स्टूडियो",
    "ऑटो",
    "मेट्रो",
    "किलो",
    "लोगो",
    "डेमो",
    "हैलो",
    "ko",
    "to",
    "ho",
    "jo",
    "wo",
    "vo",
    "do",
    "lo",
    "so",
    "no",
    "liye",
    "isliye",
    "chahiye",
    "photo",
    "video",
    "radio",
    "studio",
    "auto",
    "metro",
    "kilo",
    "logo",
    "demo",
    "zero",
    "hello",
    "na",
];

/// If in doubt, yes: then the letter is written, and the person hears how to say that it is to be sent.
pub(super) fn tells_the_reader(letter: &[Word]) -> bool {
    letter.iter().enumerate().any(|(at, word)| {
        let is_last = word.is_parted || at + 1 == letter.len();
        let word = word.plain.as_str();
        let ends = |with: &[&str]| with.iter().any(|end| word.ends_with(end));
        let is_order = is(SEND, word) || is(DELETE, word) || is(DOES, word);
        is_order && !is(NO_ORDERS, word)
            || ends(ENDS) && !is(NO_ORDERS, word)
            || is_last && (is(LAST, word) || ends(ENDS_LAST) && word != "na")
    })
}
