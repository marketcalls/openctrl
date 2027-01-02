//! What a sentence about a video means, without an AI. As everywhere, every word of it has to fit, or it means nothing here.
//!
//! What is asked is always something else: [`read`] before a recording, [`during`] while it runs, and [`understand`] in the window for
//! cutting. So the same word can mean something else in each of them, such as "stop".
//!
//! For cutting, [`reading`] takes a sentence apart into its orders, and each kind of order has a module that reads it from the first
//! to the last word. [`when`] reads all times and places.

mod about;
mod ask;
mod cut;
mod during;
mod hide;
mod keep;
mod kept;
mod look;
mod reading;
mod silent;
mod sound;
mod start;
#[cfg(test)]
mod tests;
mod watch;
mod when;

pub use ask::{answer, request};
pub use during::{EndsAnd, EndsBefore, during, ends_and, ends_before, names_the_recording};
pub use kept::{Wanted, wanted, wanted_with_its_end};
pub use silent::makes_silent;
pub use start::read;
pub(crate) use start::{named_sources, records_sounds_alone, sounds_alone};

use super::{Cut, Millis, Order};
use crate::editor;
use crate::editor::said::heard::{Heard, with_others};
use crate::editor::said::phrase::Sentence;
use crate::indian::film::{in_english, names_a_length};
use crate::local;
use crate::safety::wants_slides;
use crate::slides::{comes_back, surely_goes_back};
use crate::spoken::{begin_of, plain_words};
use reading::{Before, Now};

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
    /// As [`Changes::cuts`](super::Changes::cuts) has them, because "number 3" counts these. They tell an AI nothing but times.
    pub cuts: Vec<Cut>,
    /// Something was taken back and nothing changed since, so "do it again" is about that.
    pub can_redo: bool,
}

/// What a sentence to the window for cutting means.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// One after the other. Certain without an AI.
    Orders(Vec<Order>),
    /// It is about the video, but it has to be thought about. An AI gets [`request`], with these words and [`Seen`], and never the
    /// video.
    ForTheAi,
    /// Nothing of it is about the video, so the rest of openctrl gets it.
    NotForTheVideo,
}

/// Words that a model for speech often takes for each other. They are tried only after nobody has understood the sentence as it is.
const HEARD: Heard = &[
    (&["cat"], "cut"),
    (&["caught"], "cut"),
    (&["cutout"], "cut"),
    (&["cutoff"], "cut"),
    (&["undue"], "undo"),
    (&["on", "do"], "undo"),
    (&["re", "do"], "redo"),
    (&["maker"], "marker"),
    (&["makers"], "markers"),
    (&["moot"], "mute"),
    (&["newt"], "mute"),
    (&["mewt"], "mute"),
    (&["choice"], "voice"),
    (&["boys"], "voice"),
    (&["jeff"], "gif"),
    (&["jiff"], "gif"),
    (&["dream"], "trim"),
    (&["paws"], "pause"),
    (&["minuet"], "minute"),
];

/// Whether nothing but a video can be meant, whatever window is in front: "cut the first ten seconds". "Delete the last five" can be
/// about mails, and "everything after 10:30" about a calendar.
pub fn is_only_for_a_video(text: &str, seen: &Seen) -> bool {
    const UNITS: [&str; 8] = [
        "second", "seconds", "sec", "secs", "minute", "minutes", "min", "mins",
    ];
    let names_one = |text: &str| {
        plain_words(text)
            .iter()
            .any(|it| UNITS.contains(&it.as_str()))
    };
    let Said::Orders(orders) = understand(text, seen) else {
        return false;
    };
    orders.iter().any(Order::cuts_a_time)
        && (names_one(text) || in_english(text).is_some_and(|text| names_one(&text)))
}

/// Only to be asked while the window for cutting is in use, because "start" and "the end" mean something else elsewhere.
pub fn understand(text: &str, seen: &Seen) -> Said {
    let nothing = editor::Seen::default();
    let said = sentence(text, &nothing);
    if said.words.is_empty() {
        return Said::NotForTheVideo;
    }
    let is_short = |sentence: &Sentence| sentence.words.len() <= reading::MOST_WORDS;
    let orders = |sentence: &Sentence| {
        let now = Now {
            seen,
            before: Before::Nothing,
            read: &Default::default(),
        };
        is_short(sentence).then(|| reading::orders(sentence, 0, now))?
    };
    let translated = || in_english(text);
    let found = orders(&said)
        .or_else(|| orders(&sentence(&translated()?, &nothing)))
        .or_else(|| orders(&with_others(&said, HEARD)?));
    match found {
        Some(orders) => Said::Orders(orders),
        None if seen.can_redo && comes_back(&text.into()) => Said::Orders(vec![Order::Redo(1)]),
        None if surely_goes_back(&text.into()) => Said::Orders(vec![Order::Undo(1)]),
        // A presentation has nothing to do with it, and is ordered the same way wherever the person is.
        None if wants_slides(begin_of(text, reading::MOST_WORDS)) => Said::NotForTheVideo,
        // Neither has what comes new from the screen.
        None if editor::begins_with_a_new_one(text) => Said::NotForTheVideo,
        // "Mute" and "louder" alone are for the loudspeaker, as everywhere else.
        None if local::read(text).is_some() => Said::NotForTheVideo,
        None if about::is_about_the_video(said.all(said.now())) || names_a_length(text) => {
            Said::ForTheAi
        }
        None => Said::NotForTheVideo,
    }
}

fn sentence<'a>(text: &'a str, nothing: &'a editor::Seen) -> Sentence<'a> {
    let sentence = Sentence::new(text, nothing);
    let words = when::with_clocks(text, sentence.words.clone());
    Sentence::of(words, &sentence)
}
