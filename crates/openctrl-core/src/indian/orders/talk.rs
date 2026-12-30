//! "Kim se baat karo" and "Kim kitta pesu": whoever says that wants a whole conversation, and says with whom.

use super::super::{DOES, is};
use super::{GIVE, Said, Word, does};

/// "Talk" in one word, said to openctrl
pub(super) const TALK: &[&str] = &["பேசு", "பேசுங்க", "பேசுங்கள்", "pesu", "pesunga", "pesungal"];
/// "Having talked", before what is to come of it: "pesi oru time fix pannu"
const HAVING_TALKED: &[&str] = &["பேசி", "பேசிட்டு", "pesi", "pesittu"];
const HAVING_DONE: &[&str] = &["करके", "karke"];
/// The things that are "done" with somebody
pub(super) const TALKS: &[&str] = &[
    "चैट",
    "बात",
    "बातें",
    "बातचीत",
    "baat",
    "baatein",
    "baatcheet",
    "batchit",
    "சாட்",
    "சேட்",
];
const GOES_ON: &[&str] = &["continue", "जारी", "jaari", "jari", "कंटिन्यू", "கன்டினியூ"];
const KEEP: &[&str] = &["रखो", "रखें", "रखिए", "rakho", "rakhiye"];
/// "I have to", "I want to", "I do": then it is the person who talks.
const THEIR_OWN: &[&str] = &[
    "है",
    "hai",
    "था",
    "tha",
    "थी",
    "thi",
    "चाहता",
    "चाहती",
    "chahta",
    "chahti",
    "चाहिए",
    "chahiye",
    "होगा",
    "hoga",
    "पड़ेगा",
    "padega",
];

/// "With". Somebody has to stand before it.
const WITH: &[&str] = &[
    "से",
    "साथ",
    "se",
    "saath",
    "sath",
    "கிட்ட",
    "கூட",
    "உடன்",
    "kitta",
    "kita",
    "kooda",
    "kuda",
];
/// The same at the end of a name
const WITH_AT_THE_END: &[&str] = &["கிட்ட", "கூட", "உடன்", "ுடன்", "ோட", "kitta", "kooda", "oda"];
/// "With them", in one word
const WITH_THEM: &[&str] = &["उससे", "उनसे", "इससे", "इनसे", "usse", "unse", "isse", "inse"];
/// Whoever says one of these before "with", or in one word with it, talks to openctrl.
const ME: &[&str] = &[
    "मुझ",
    "मेरे",
    "हम",
    "हमारे",
    "mujh",
    "mere",
    "hum",
    "ham",
    "hamare",
    "என்",
    "எங்க",
    "என்னோட",
    "en",
    "enga",
    "ennoda",
];
const WITH_ME: &[&str] = &[
    "मुझसे",
    "हमसे",
    "mujhse",
    "humse",
    "hamse",
    "enkitta",
    "engitta",
    "ennoda",
    "enkooda",
    "engakitta",
    "engakooda",
    "engaloda",
    "என்கிட்ட",
    "என்னோட",
    "என்கூட",
    "என்னுடன்",
    "எங்ககிட்ட",
    "எங்ககூட",
    "எங்களோட",
];

/// What the words here say about a conversation, and how many they are. A no is found where every other one is.
pub(super) fn said(earlier: &[Word], words: &[&str], last: &str) -> Option<Said<'static>> {
    let order = |verb, length| {
        Some(Said {
            verb,
            is_no: false,
            length,
        })
    };
    let first = *words.first()?;
    let is_talk = first == "chat" || first == "conversation" || is(TALKS, first);
    let next = words.get(1).copied().unwrap_or_default();
    let after = words.get(2).copied().unwrap_or_default();
    if is_talk && is(GOES_ON, next) && (does(after) || is(KEEP, after)) {
        return order("go on", 3);
    }
    if !names_somebody(earlier) {
        return None;
    }
    let has_an_end = is(HAVING_TALKED, first) || is_talk && is(HAVING_DONE, next);
    if has_an_end && is(DOES, last) {
        return order("chat", if is(HAVING_DONE, next) { 2 } else { 1 });
    }
    if is(TALK, first) {
        return order("chat", 1);
    }
    let is_given = is(&["कर", "kar"], next) && is(GIVE, after);
    let length = if is_given { 3 } else { 2 };
    let is_theirs = words.get(length).is_some_and(|word| is(THEIR_OWN, word));
    let is_done = is_given || is(DOES, next) || is(&["करना", "karna"], next);
    (is_talk && is_done && !is_theirs).then_some(())?;
    order("chat", length)
}

/// "Kim se", "Kim ke saath", "Kimkitta"
fn names_somebody(earlier: &[Word]) -> bool {
    earlier.iter().enumerate().any(|(at, word)| {
        let word = word.plain.as_str();
        let before = at.checked_sub(1).map(|at| earlier[at].plain.as_str());
        let is_behind = is(WITH, word) && before.is_some_and(|before| !is(ME, before));
        let is_in_one = !is(WITH, word) && WITH_AT_THE_END.iter().any(|end| word.ends_with(end));
        is(WITH_THEM, word) || !is(WITH_ME, word) && (is_behind || is_in_one)
    })
}
