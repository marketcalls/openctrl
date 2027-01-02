//! The few sentences that count while it records. Everything else was said in the video, so a sentence has to be all that somebody
//! said between two breaths, and there are no more words for it than a person can remember.

use super::wanted_with_its_end;
use crate::command::{Meaning, bare, opens_something, understand};
use crate::film::During;
use crate::indian;
use crate::safety::wants_slides;
use crate::short::{Short, is_enough, names_the_task, short};
use crate::spoken::plain_words;

const PHRASES: &[(During, &[&str])] = &[
    (
        During::Pause,
        &[
            "pause",
            "pause it",
            "pause this",
            "pause here",
            "pause the recording",
            "pause recording",
            "pause the video",
            "pause for a moment",
            "pause for a second",
            "make a pause",
        ],
    ),
    (
        During::GoOn,
        &[
            "go on recording",
            "continue recording",
            "continue the recording",
            "resume recording",
            "resume the recording",
            "keep recording",
            "record again",
            "start again",
            "unpause",
        ],
    ),
    (
        During::Stop,
        &[
            "stop recording",
            "stop the recording",
            "stop this recording",
            "stop the video",
            "stop the camera",
            "end the recording",
            "end recording",
            "end the video",
            "finish recording",
            "finish the recording",
            "finish the video",
            "recording off",
            "that is all",
            "thats all",
            "that was all",
            "i am done recording",
            "im done recording",
        ],
    ),
    // Few, because nothing brings it back. "Delete the video" is what somebody says who shows how to do that.
    (
        During::ThrowAway,
        &[
            "throw it away",
            "throw that away",
            "throw this away",
            "throw the recording away",
            "throw away the recording",
            "throw this recording away",
            "discard the recording",
            "discard this recording",
            "delete the recording",
            "delete this recording",
            "stop and throw it away",
            "stop and delete it",
        ],
    ),
    (
        During::Mark,
        &[
            "mark this",
            "mark that",
            "mark it",
            "mark here",
            "mark this place",
            "mark this moment",
            "mark this point",
            "mark this spot",
            "mark this part",
            "remember this place",
            "remember this moment",
            "remember this point",
            "set a mark",
            "set a mark here",
            "set a marker",
            "set a marker here",
            "add a marker",
            "add a mark",
            "put a marker here",
            "put a mark here",
            "new marker",
            "marker",
            "bookmark this",
        ],
    ),
];

/// "Stop recording and save it": it ends, and then something happens with the video.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndsAnd<'a> {
    /// What they want with it, see [`wanted_with_its_end`].
    pub then: &'a str,
    /// They said "recording". "Stop and send it to Mara" can also be about a task that runs beside it.
    pub is_named: bool,
}

/// "Stop recording and make a presentation about water": it ends, and the rest has nothing to do with the video.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndsBefore<'a> {
    /// An order like any other.
    pub then: &'a str,
    /// They said "recording".
    pub is_named: bool,
    /// Nobody says that to those who watch the video. "Stop recording and then you look at the list" can be a part of it.
    pub is_sure: bool,
}

/// Nothing if the rest has nothing to do with the video. Then the sentence may be something that they explain, see [`ends_before`].
pub fn ends_and(text: &str) -> Option<EndsAnd<'_>> {
    ends(text, |then| wanted_with_its_end(then).is_some())
        .map(|(then, is_named)| EndsAnd { then, is_named })
}

pub fn ends_before(text: &str) -> Option<EndsBefore<'_>> {
    if during(text).is_some() || ends_and(text).is_some() {
        return None;
    }
    let (then, is_named) = ends(text, |then| !plain_words(then).is_empty())?;
    Some(EndsBefore {
        then,
        is_named,
        is_sure: is_named && is_surely_an_order(then),
    })
}

fn is_surely_an_order(text: &str) -> bool {
    let takes = || {
        let meant = understand(text, &[]);
        matches!(meant, Meaning::Take(_) | Meaning::Record(_))
    };
    wants_slides(text) || opens_something(text) || takes()
}

/// What comes after the end, and whether they said what ends.
fn ends(text: &str, counts: impl Fn(&str) -> bool) -> Option<(&str, bool)> {
    const JOINTS: &[&str] = &[
        ", and then ",
        " and then ",
        ", then ",
        " then ",
        ", and ",
        " and ",
        ", ",
        ". ",
        "। ",
        " और फिर ",
        " और ",
        " फिर ",
        " அப்புறம் ",
        " பிறகு ",
    ];
    let at_a_joint = |joint: &&str| {
        let at = text.find(joint)?;
        Some((text[..at].to_owned(), &text[at + joint.len()..]))
    };
    let parts = JOINTS.iter().filter_map(at_a_joint);
    let mut parts = parts.chain(indian::film::having_ended(text));
    parts.find_map(|(before, then)| {
        let ends = during(&before) == Some(During::Stop) && counts(then);
        ends.then(|| (then.trim(), names_the_recording(&before)))
    })
}

/// "Stop recording", and not only "stop".
pub fn names_the_recording(text: &str) -> bool {
    indian::film::names_the_recording(&plain_words(text))
}

/// What is meant while it records. Whatever is understood here belongs to openctrl and is cut out when the video is opened.
pub fn during(text: &str) -> Option<During> {
    let words = plain_words(&bare(text));
    let all = words.join(" ");
    let found = PHRASES.iter().find(|(_, known)| known.contains(&&*all));
    if let Some((what, _)) = found {
        return Some(*what);
    }
    if let Some(what) = indian::film::during(&words) {
        return Some(what);
    }
    let has = |known: &[&str]| words.iter().any(|word| known.contains(&&**word));
    match short(text)? {
        Short::Stop if names_the_task(text) => None,
        // "Never mind", "leave it" and "no, don't" end a task, but somebody who explains something says them as well.
        Short::Stop if has(&["no", "dont", "mind", "nevermind", "leave", "forget", "not"]) => {
            has(&["stop", "cancel", "halt", "abort"]).then_some(During::Stop)
        }
        // The same in Tamil and Hindi: "வேண்டாம்" and "बस" are also "not needed" and "enough".
        Short::Stop if is_enough(text) || indian::NEVER_MIND.contains(&&*all) => None,
        Short::Stop => Some(During::Stop),
        // "One second" is no wish for a pause.
        Short::Wait => {
            (has(&["wait", "hold", "hang", "pause"]) || has(indian::WAIT)).then_some(During::Pause)
        }
        // "Try again" and "do it" are about a task.
        Short::GoOn
            if has(&[
                "try", "retry", "do", "time", "finish", "task", "yes", "ahead",
            ]) =>
        {
            None
        }
        Short::GoOn => Some(During::GoOn),
        _ => None,
    }
}
