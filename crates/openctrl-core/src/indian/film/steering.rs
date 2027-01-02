//! What steers a recording in Hindi and Tamil, put together from what is named and what is done: "रिकॉर्डिंग को थोड़ी देर रोको",
//! "வீடியோவை முடி". Sentences that say it in another way stand in `verbs.rs`.

use super::verbs::{AGAIN, BEGIN, WHILE_RECORDING};
use super::{is, known, names_the_recording, plain};
use crate::film::During;
use crate::indian::{AT_THE_END, DO, does, is_a_while, is_turned_by_na};

const ENDS: &[&str] = &[
    "बंद",
    "बन्द",
    "रोको",
    "रोक",
    "रोकें",
    "रोकिए",
    "रुको",
    "रुक",
    "रुकिए",
    "खत्म",
    "खतम",
    "समाप्त",
    "स्टॉप",
    "band",
    "bandh",
    "roko",
    "rok",
    "ruko",
    "khatm",
    "khatam",
    "samapt",
    "stop",
    "நிறுத்து",
    "நிறுத்துங்க",
    "நிறுத்துங்கள்",
    "நிறுத்திடு",
    "நிறுத்திடுங்க",
    "நிறுத்தவும்",
    "முடி",
    "முடிங்க",
    "முடிக்கவும்",
    "முடிச்சிடு",
    "முடிச்சிடுங்க",
    "முடித்துவிடு",
    "ஸ்டாப்",
    "niruthu",
    "niruththu",
    "niruthidu",
    "mudi",
    "mudichidu",
];
const PAUSES: &[&str] = &["पॉज", "पाज", "पॉस", "பாஸ்", "pause"];
const GOES_ON: &[&str] = &[
    "जारी",
    "चालू",
    "कंटिन्यू",
    "jaari",
    "jari",
    "chalu",
    "தொடரு",
    "தொடருங்க",
    "தொடரட்டும்",
    "thodaru",
];
const KEEP: &[&str] = &["रखो", "रखें", "रखिए", "rakho"];
const DELETES: &[&str] = &[
    "हटाओ",
    "हटा",
    "हटाइए",
    "मिटाओ",
    "मिटा",
    "मिटाइए",
    "डिलीट",
    "फेंक",
    "फेंको",
    "hatao",
    "hata",
    "mitao",
    "mita",
    "delete",
    "phenk",
    "அழி",
    "அழிச்சிடு",
    "நீக்கு",
    "நீக்கிடு",
    "டெலீட்",
    "டிலீட்",
    "azhi",
    "neekku",
];
/// "For", and the end of a word that says what is done with it.
const BETWEEN: &[&str] = &["को", "के", "लिए", "से", "ko", "ke", "liye", "se"];
const ONCE_MORE: &[&str] = &["फिर", "दोबारा", "phir", "dobara"];

/// What is meant while it records, in words without signs.
pub(crate) fn during(words: &[String]) -> Option<During> {
    let mut words: Vec<String> = words.iter().map(|it| plain(it)).collect();
    if is_turned_by_na(&words) {
        return None;
    }
    while words.len() > 1
        && words
            .last()
            .is_some_and(|it| does(it) || is(DO, it) || is(AT_THE_END, it))
    {
        words.pop();
    }
    words.retain(|it| it != "को" && it != "ko");
    let all = words.join(" ");
    let is_it = |known: &&str| {
        let known: Vec<String> = known.split(' ').map(plain).collect();
        known.join(" ") == all
    };
    let found = WHILE_RECORDING
        .iter()
        .find(|(_, known)| known.iter().any(is_it));
    found
        .map(|(what, _)| *what)
        .or_else(|| put_together(&words))
}

fn put_together(words: &[String]) -> Option<During> {
    let words = match words {
        [before @ .., keep] if is(KEEP, keep) => before,
        words => words,
    };
    let (verb, before) = words.split_last()?;
    let (names, is_for_a_while) = without_a_while(before);
    let (again, names): (Vec<_>, Vec<_>) = names
        .into_iter()
        .filter(|it| !is(BETWEEN, it))
        .partition(|it| is(AGAIN, it) || is(ONCE_MORE, it));
    let is_recording = |it: &&String| names_the_recording(std::slice::from_ref(*it));
    let is_this = |it: &&String| known(super::WORDS, it) == Some("this");
    let is_video = |it: &&String| known(super::WORDS, it) == Some("video");
    if !names
        .iter()
        .all(|it| is_recording(it) || is_this(it) || is_video(it))
    {
        return None;
    }
    let names_it = names.iter().any(|it| is_recording(it) || is_video(it));
    let is_named_or_alone = names_it || names.is_empty();
    if !again.is_empty() {
        return (is(BEGIN, verb) && is_named_or_alone).then_some(During::GoOn);
    }
    match () {
        () if is(PAUSES, verb) => Some(During::Pause),
        () if is(ENDS, verb) && is_for_a_while => Some(During::Pause),
        () if is(ENDS, verb) && names_it => Some(During::Stop),
        () if is(GOES_ON, verb) && names_it => Some(During::GoOn),
        // Nothing brings it back, and "delete the video" is what somebody says who shows how to do that.
        () if is(DELETES, verb) && names.iter().any(is_recording) => Some(During::ThrowAway),
        () => None,
    }
}

/// The words without "for a while", and whether it was there.
fn without_a_while(words: &[String]) -> (Vec<&String>, bool) {
    let at = words
        .windows(2)
        .position(|two| is_a_while(&two[0], &two[1]));
    let is_rest = |place: usize| at.is_none_or(|at| place != at && place != at + 1);
    let rest = words.iter().enumerate();
    let rest = rest
        .filter(|(place, _)| is_rest(*place))
        .map(|(_, word)| word);
    (rest.collect(), at.is_some())
}
