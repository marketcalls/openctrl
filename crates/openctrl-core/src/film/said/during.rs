//! The few sentences that count while it records. Everything else was said in the video, so a sentence has to be all that somebody
//! said between two breaths, and there are no more words for it than a person can remember.

use crate::command::bare;
use crate::film::During;
use crate::indian;
use crate::short::{Short, short};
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
        // "Never mind", "leave it" and "no, don't" end a task, but somebody who explains something says them as well.
        Short::Stop if has(&["no", "dont", "mind", "nevermind", "leave", "forget", "not"]) => {
            has(&["stop", "cancel", "halt", "abort"]).then_some(During::Stop)
        }
        Short::Stop if has(indian::NOT_NEEDED) => {
            let ends_it = |word: &String| {
                let word = &word.as_str();
                indian::STOP.contains(word) && !indian::NOT_NEEDED.contains(word)
            };
            words.iter().any(ends_it).then_some(During::Stop)
        }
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
