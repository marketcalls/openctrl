//! "Kim kitta naalaikku varen nu sollu", "Kim ko kal aaunga bol do": what somebody is to hear stands between the name and the verb.

use super::super::is;
use super::{SAID, Said, Word, does, verb};

/// "With" or "to", behind the name
const TO: &[&str] = &["को", "से", "ko", "se", "kitta", "கிட்ட"];
const TO_AT_THE_END: &[&str] = &["kitta", "கிட்ட"];
/// Then openctrl itself is to say something.
const ME: &[&str] = &[
    "मुझ",
    "मुझे",
    "मुझको",
    "हमें",
    "हम",
    "mujh",
    "mujhe",
    "mujhko",
    "humein",
    "hame",
    "hum",
    "en",
    "enkitta",
    "enakku",
    "engakitta",
    "என்",
    "என்கிட்ட",
    "எனக்கு",
    "எங்ககிட்ட",
];
/// "That", behind what is said in Tamil. Often it is the end of the word before.
const THAT: &[&str] = &["nu", "nnu", "endru", "enru", "னு", "ன்னு", "என்று", "என"];
const THAT_AT_THE_END: &[&str] = &["nnu", "ன்னு", "னு"];
/// "Say", and not "batao", which can also mean that openctrl is to say it.
const SAY: &[&str] = &["बोलो", "बोल", "कहो", "कह", "bolo", "bol", "kaho", "keh"];
/// "What happened to Kim" is no message to Kim.
const ASKS: &[&str] = &[
    "kya",
    "kab",
    "kaun",
    "kahan",
    "kahaan",
    "kitna",
    "kitne",
    "kitni",
    "kaise",
    "kyun",
    "kyon",
    "kaunsa",
    "क्या",
    "कब",
    "कौन",
    "कहाँ",
    "कहां",
    "कितना",
    "कितने",
    "कितनी",
    "कैसे",
    "क्यों",
    "enna",
    "eppo",
    "yaar",
    "yaaru",
    "enga",
    "evlo",
    "evvalavu",
    "yen",
    "en",
    "eppadi",
    "ethana",
    "என்ன",
    "எப்போ",
    "யார்",
    "யாரு",
    "எங்க",
    "எவ்ளோ",
    "எவ்வளவு",
    "ஏன்",
    "எப்படி",
    "எத்தனை",
];

pub(super) fn said(earlier: &[Word], words: &[&str]) -> Option<Said<'static>> {
    let (verb, length) = verb(words).filter(|(verb, _)| *verb == "tell")?;
    debug_assert_eq!(verb, "tell");
    let plain: Vec<_> = earlier.iter().map(|word| word.plain.as_str()).collect();
    let to = plain.iter().rposition(|word| is_to(word))?;
    let is_name = !is(TO, plain[to]);
    let whom = if is_name {
        plain[to]
    } else {
        plain[..to].last()?
    };
    let message = &plain[to + 1..];
    let last = message.last()?;
    let is_quoted = is(THAT, last) || THAT_AT_THE_END.iter().any(|end| last.ends_with(end));
    let is_said = is_quoted || is(SAY, words[0]);
    let is_other = |word: &&str| {
        is(ASKS, word)
            || is(ME, word)
            || does(word)
            || self::verb(&[*word]).is_some()
            || SAID.iter().any(|said| word.starts_with(said))
    };
    let is_for_them = !is(ME, whom) && !message.iter().any(is_other);
    (is_said && is_for_them).then_some(Said {
        verb: "tell",
        is_no: false,
        length,
    })
}

fn is_to(word: &str) -> bool {
    is(TO, word) || TO_AT_THE_END.iter().any(|end| word.ends_with(end))
}
