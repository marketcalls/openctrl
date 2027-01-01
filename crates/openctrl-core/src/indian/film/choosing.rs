//! What people say about a video while they choose what is in it: "मेरी आवाज़ के साथ", "video बनाओ", "शुरू करो".

use super::words::{BEGIN, RECORD, RECORDING};
use super::{as_words, in_order, is, is_source, with_sources, words};
use crate::indian::choosing::in_english;
use crate::indian::{AT_THE_END, does};

/// Verbs that say nothing more than that it should be so.
const MAKES: &[&str] = &[
    "बनाओ",
    "बनाइए",
    "लो",
    "लीजिए",
    "बदलो",
    "चाहिए",
    "banao",
    "lo",
    "badlo",
    "chahiye",
    "எடு",
    "எடுங்க",
    "ஆக்கு",
    "மாத்து",
    "வேணும்",
    "edu",
    "maathu",
    "venum",
];
const ON: &[&str] = &["on", "ऑन", "ஆன்"];
const ENDS: &[&str] = &["बंद", "बन्द", "band", "bandh", "ஆஃப்", "நிறுத்து", "off"];
const NOT: &[&str] = &["नहीं", "nahi", "nahin", "வேண்டாம்", "வேணாம்", "vendam", "venam"];

/// The same in English. Nothing if it is not about a video, or if one of its words is not known.
pub(crate) fn while_choosing(text: &str) -> Option<String> {
    if let Some(alone) = alone(&words(text)) {
        return Some(alone);
    }
    // "दूसरी विंडो मेरी आवाज़ के साथ": the thing is known to the others, and stands in front.
    let all: Vec<_> = text.split_whitespace().collect();
    (1..all.len()).find_map(|at| {
        let rest = words(&all[at..].join(" "));
        // In Tamil "with" is the end of the word: "குரலோட".
        let with = with(&rest).or_else(|| sources(&rest, "with"))?;
        Some(format!("{} {with}", in_english(&all[..at].join(" "))?))
    })
}

fn alone(all: &[String]) -> Option<String> {
    let all = without_verbs(all);
    match all {
        [recording, begin] if is(RECORDING, recording) && is(BEGIN, begin) => {
            return Some("start recording".into());
        }
        [begin] if is(BEGIN, begin) => return Some("start".into()),
        [record] if is(RECORD, record) => return Some("record it".into()),
        [names @ .., switch] if is(BEGIN, switch) || is(ON, switch) => {
            return sources(names, "with");
        }
        [names @ .., switch] if is(ENDS, switch) || is(NOT, switch) => {
            return sources(names, "without");
        }
        _ => {}
    }
    let names = in_order(all);
    match as_words(&names)[..] {
        [what @ ("video" | "picture")] | ["a" | "this", what @ ("video" | "picture")] => {
            Some(what.into())
        }
        _ => sources(all, "with").or_else(|| with(all)),
    }
}

fn without_verbs(mut all: &[String]) -> &[String] {
    while let [before @ .., last] = all
        && !before.is_empty()
        && (does(last) || is(AT_THE_END, last) || is(MAKES, last))
    {
        all = before;
    }
    all
}

/// Names and nothing else, such as "मेरी आवाज़".
fn sources(all: &[String], word: &str) -> Option<String> {
    let names = in_order(all);
    let names = as_words(&names);
    (!names.is_empty() && names.iter().all(is_source))
        .then(|| format!("{word} {}", names.join(" ")))
}

/// Names with "with" and "without", and nothing else.
fn with(all: &[String]) -> Option<String> {
    let names = in_order(without_verbs(all));
    let mut names = as_words(&names);
    let with = with_sources(&mut names)?;
    (names.is_empty() && !with.is_empty()).then(|| with.trim().into())
}
