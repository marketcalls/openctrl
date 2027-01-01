//! What a sentence about a video means, without an AI. As everywhere, every word of it has to fit, or it means nothing here.
//!
//! What is asked is always something else: [`read`] before a recording, [`during`] while it runs, and [`understand`] in the window for
//! cutting. So the same word can mean something else in each of them, such as "stop".

use super::{During, Millis, Order, Record};
use crate::short::{Short, short};
use crate::spoken::plain_words;

/// "Record this window with my voice". Nothing for everything that is no wish for a recording.
pub fn read(_text: &str) -> Option<Record> {
    // No sentence is understood as one yet. That is the safe side: a recording never begins because of a wrong guess.
    None
}

/// What is meant while it records. The sentence belongs to openctrl then, so the app notes its place for cutting it out.
pub fn during(text: &str) -> Option<During> {
    match short(text) {
        Some(Short::Stop) => return Some(During::Stop),
        Some(Short::Wait) => return Some(During::Pause),
        Some(Short::GoOn) => return Some(During::GoOn),
        _ => {}
    }
    let words = plain_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["pause"] | ["pause", "it" | "please"] | ["please", "pause"] => Some(During::Pause),
        _ => None,
    }
}

/// What the window for cutting knows at the moment when somebody says something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Of the recording, and where the person is in it.
    pub length: Millis,
    pub here: Millis,
    pub plays: bool,
    /// A part is chosen in the timeline.
    pub is_chosen: bool,
    /// How many places were marked while it recorded, and how many areas are hidden now.
    pub marks: usize,
    pub hidden: usize,
}

/// What a sentence to the window for cutting means.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// One after the other. Certain without an AI.
    Orders(Vec<Order>),
    /// It is about the video, but it has to be thought about. An AI gets these words and [`Seen`], and never the video.
    ForTheAi,
    /// Nothing of it is about the video, so the rest of openctrl gets it.
    NotForTheVideo,
}

/// Only to be asked while the window for cutting is in use.
pub fn understand(_text: &str, _seen: &Seen) -> Said {
    // Nothing is understood yet, so everything goes the way that it goes without this window.
    Said::NotForTheVideo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_can_be_paused_and_ended_in_three_languages() {
        for (text, meant) in [
            ("Stop.", Some(During::Stop)),
            ("stop it", Some(During::Stop)),
            ("रुको", Some(During::Stop)),
            ("Wait.", Some(During::Pause)),
            ("Pause", Some(During::Pause)),
            ("please pause", Some(During::Pause)),
            ("Go on.", Some(During::GoOn)),
            ("continue", Some(During::GoOn)),
            // What a person says in their video
            ("then we stop the machine", None),
            ("a short pause is good for you", None),
            ("", None),
        ] {
            assert_eq!(during(text), meant, "{text}");
        }
    }
}
