//! "Laptop band kar do", "ஸ்லீப்ல போடு", "trash khali karo": what a request orders for the computer itself and for its trash.

use super::super::{CLOSED, is};
use super::{Said, Word, done};

const OFF: &[&str] = &[
    "off",
    "ऑफ",
    "ऑफ़",
    "ஆஃப்",
    "ஆப்",
    "ಆಫ್",
    "ఆఫ్",
    "ഓഫ്",
    "অফ",
    "ઑફ",
    "ਆਫ",
];
/// The beginnings, because Tamil and others put an ending behind them.
const COMPUTER: &[&str] = &[
    "computer",
    "laptop",
    "desktop",
    "system",
    "macbook",
    "कंप्यूटर",
    "कम्प्यूटर",
    "कॉम्प्युटर",
    "कॉम्प्यूटर",
    "लैपटॉप",
    "सिस्टम",
    "கம்ப்யூட்டர",
    "கணினி",
    "லேப்டாப்",
    "சிஸ்டம்",
    "కంప్యూటర్",
    "ల్యాప్\u{200c}టాప్",
    "ల్యాప్టాప్",
    "ಕಂಪ್ಯೂಟರ್",
    "ಲ್ಯಾಪ್\u{200c}ಟಾಪ್",
    "ಲ್ಯಾಪ್ಟಾಪ್",
    "കമ്പ്യൂട്ട",
    "ലാപ്ടോപ്പ",
    "কম্পিউটার",
    "ল্যাপটপ",
    "કમ્પ્યુટર",
    "લેપટોપ",
    "ਕੰਪਿਊਟਰ",
];
/// Whole words, because many others begin like them.
const COMPUTER_ALONE: &[&str] = &["pc", "mac"];
/// Between the thing and what is done to it
const TO_IT: &[&str] = &["को", "ko", "ने", "ne", "ah", "ஐ", "ku"];
const TRASH: &[&str] = &[
    "trash",
    "recycle",
    "bin",
    "kachra",
    "kuppai",
    "कचरा",
    "कचरे",
    "रीसायकल",
    "रिसायकल",
    "ट्रैश",
    "குப்பை",
    "ரீசைக்கிள்",
    "ட்ராஷ்",
    "ట్రాష్",
    "ಟ್ರಾಶ್",
    "રીસાયકલ",
];
const SLEEP: &[&str] = &["sleep", "स्लीप", "ஸ்லீப்", "ಸ್ಲೀಪ್", "స్లీప్", "സ്ലീപ്പ"];
/// "Mode" and "in"
const IN_MODE: &[&str] = &[
    "mode",
    "modela",
    "मोड",
    "மோட்",
    "மோடுல",
    "mein",
    "me",
    "में",
    "la",
    "ல",
    "par",
    "पर",
];
const PUT: &[&str] = &[
    "daalo",
    "dalo",
    "डालो",
    "rakho",
    "रखो",
    "podu",
    "podunga",
    "pottudu",
    "போடு",
    "போடுங்க",
    "போட்டுடு",
];
const PUT_AND_GIVE: &[&str] = &["daal", "dal", "डाल", "rakh", "रख"];

pub(super) fn said(earlier: &[Word], words: &[&str]) -> Option<Said<'static>> {
    let order = |verb, length| Said {
        verb,
        is_no: false,
        length,
    };
    let sleeps = || put_to_sleep(words).map(|length| order("sleep", length));
    let ends = || switched_off(earlier, words).map(|length| order("turn off", length));
    sleeps().or_else(ends)
}

/// Whoever deletes "what is in the trash" empties it.
pub(super) fn is_about_the_trash(earlier: &[Word]) -> bool {
    earlier.iter().any(|word| begins(TRASH, &word.plain))
}

fn begins(all: &[&str], word: &str) -> bool {
    all.iter().any(|it| word.starts_with(it))
}

/// "Computer band karo". Not "computer ka wifi band karo".
fn switched_off(earlier: &[Word], words: &[&str]) -> Option<usize> {
    let mut before = earlier.iter().rev().map(|word| word.plain.as_str());
    let thing = before.find(|word| !is(TO_IT, word))?;
    let is_computer = begins(COMPUTER, thing) || is(COMPUTER_ALONE, thing);
    let (first, rest) = words.split_first()?;
    let is_off = is(CLOSED, first) || is(OFF, first);
    (is_computer && is_off).then_some(())?;
    done(rest).map(|length| length + 1)
}

/// "Sleep mode mein daal do", "ஸ்லீப்ல போடு"
fn put_to_sleep(words: &[&str]) -> Option<usize> {
    let (first, rest) = words.split_first()?;
    begins(SLEEP, first).then_some(())?;
    let between = rest.iter().take_while(|word| is(IN_MODE, word)).count();
    let rest = &rest[between..];
    let put = match rest {
        [put, ..] if is(PUT, put) => Some(1),
        [put, give, ..] if is(PUT_AND_GIVE, put) && is(super::GIVE, give) => Some(2),
        _ => done(rest),
    };
    put.map(|length| 1 + between + length)
}
