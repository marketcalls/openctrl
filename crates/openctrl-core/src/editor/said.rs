//! What a sentence to the editor means, without an AI. Every word of it has to fit, or nothing is done: a wrong mark on the
//! picture annoys more than a second of waiting.
//!
//! [`reading`] cuts a sentence into its orders. Each kind of order has a module that reads it from the first to the last word, out
//! of the same few pieces: how much, which color, which marks, where, and how something looks.
//!
//! The pieces that are open to the crate also read what somebody says about a video, see [`crate::film`].

pub(crate) mod about;
pub(crate) mod amount;
pub(crate) mod ask;
mod asked;
pub(crate) mod change;
mod color;
mod effect;
mod further;
mod half;
pub(crate) mod heard;
mod indian;
mod looks;
mod open;
mod part;
pub(crate) mod phrase;
mod picture;
pub(crate) mod place;
mod put;
mod reading;
mod slides;
mod take;
#[cfg(test)]
mod tests;
mod which;
pub(crate) mod wider;
pub(crate) mod words;

pub use about::{has_consequences, is_harmless, is_only_for_a_picture};
pub use ask::{answer, is_for_others, request};
pub use asked::Asked;
pub use further::{Sends, answered_number, place, sends, sends_video, shows_numbers};
pub use half::{misses, wants_the_other};

use super::{Order, Said, Tool};
use crate::slides::{comes_back, surely_goes_back};
use crate::taking;
use phrase::Sentence;

/// What the editor knows at the moment when somebody says something.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// How many there are on the picture.
    pub marks: usize,
    /// At least one of them is chosen.
    pub is_chosen: bool,
    /// A part of the picture itself is chosen.
    pub has_part: bool,
    /// The one in the hand.
    pub tool: Tool,
    /// How many numbers stand on the picture, because something fits more than once. While they do, a number alone comes back as
    /// `Order::Choose(Which::Numbers(..))`, and it is the answer.
    pub numbers: usize,
    /// The names of the person's own styles.
    pub styles: Vec<String>,
    /// Something was taken back and nothing changed since, so "do it again" is about that.
    pub can_redo: bool,
}

/// Only to be asked while the editor is in use, because "close" and "bigger" mean something else elsewhere.
pub fn understand(text: &str, seen: &Seen) -> Said {
    let sentence = Sentence::new(text, seen);
    if sentence.words.is_empty() || slides::are_ordered(text) {
        return Said::NotForTheEditor;
    }
    let is_indian = indian::is_it(&sentence.words);
    if let Some(orders) = (!is_indian).then(|| orders(&sentence)).flatten() {
        return Said::Orders(orders);
    }
    if about::is_written_elsewhere_in_indian(text, &sentence) {
        return Said::NotForTheEditor;
    }
    let translated = indian::in_english(text);
    let orders = translated
        .and_then(|text| orders(&Sentence::new(&text, seen)))
        .or_else(|| heard::otherwise(&sentence).and_then(|again| self::orders(&again)));
    match orders {
        Some(orders) => Said::Orders(orders),
        None if seen.can_redo && comes_back(&text.into()) => Said::Orders(vec![Order::Redo(1)]),
        None if surely_goes_back(&text.into()) => Said::Orders(vec![Order::Undo(1)]),
        None if about::is_a_story(&sentence) => Said::NotForTheEditor,
        None if takes_another(text) => Said::NotForTheEditor,
        None if about::is_about_the_picture(&sentence) => Said::ForTheAi,
        None => Said::NotForTheEditor,
    }
}

/// "Take a picture of the screen and save it": what is said about a picture there is about one that does not exist yet.
fn takes_another(text: &str) -> bool {
    taking::read(text).is_some() || taking::read_with_more(text).is_some()
}

fn orders(sentence: &Sentence) -> Option<Vec<Order>> {
    let is_short = sentence.words.len() <= reading::MOST_WORDS;
    is_short.then(|| reading::orders(sentence, 0, sentence.now()))?
}
