//! Everyday words for what openctrl does without any AI: "zoom in a bit", "close this", "volume 60, no, 45".
//!
//! Only whole sentences count, and in doubt the AI gets them. "Zoom in a bit on the roof in the photo" is none of them. The command
//! asks here last, so nothing that had a meaning before has another one now.
//!
//! [`read`] tries the English of `english.rs` first, and then the Indian languages, see [`indian::everyday`]. Both are lists of
//! [`patterns`](fits) that stand beside what they mean, so that whoever speaks the language can read and correct them.

mod english;
#[cfg(test)]
pub(crate) mod tests;

use crate::action::{Dial, Direction, Position};
use crate::command::Meaning;
use crate::indian;
use crate::local::{self, Local, Playing};
use crate::touch::{self, Stroke, Touch, Wanted};

pub(crate) use english::as_meant;

/// What the patterns beside it mean.
pub(crate) type Said = (Meaning, &'static [&'static str]);

/// Nobody needs more words for one of these, also with the reason for it.
const MOST_WORDS: usize = 16;

/// Nothing if the words may say anything else, or anything more.
pub(crate) fn read(text: &str) -> Option<Meaning> {
    let words: Vec<_> = text.split_whitespace().collect();
    (words.len() <= MOST_WORDS && !has_odd_number(&words)).then_some(())?;
    english::read(text).or_else(|| indian::everyday::read(text))
}

/// What openctrl knows in the same words, or in these of every day. For "next tab pannu" and for words without what stood around them.
/// What changes a text needs to be said exactly, because "cut" and "new line" are words of a sentence as well.
pub(crate) fn usual(text: &str) -> Option<Meaning> {
    english::read(text).or_else(|| known(text))
}

fn known(text: &str) -> Option<Meaning> {
    if let Some(local) = local::read(text) {
        let is_plain = matches!(
            local,
            Local::Adjust(_) | Local::Scroll(_) | Local::Arrange(_) | Local::SideBySide
        );
        return is_plain.then_some(Meaning::Do(local));
    }
    match touch::read(text)? {
        touch @ Touch::Keys(Stroke::Wanted(wanted), _) if !wanted.changes_a_text() => {
            Some(Meaning::Touch(touch))
        }
        _ => None,
    }
}

/// "Volume -10" is a step, "20 - 35" goes from one to the other, and "2.5" is no percentage. Without their signs, all of them would
/// be something else.
fn has_odd_number(words: &[&str]) -> bool {
    let is_odd = |word: &&str| {
        let number = word.trim_end_matches([',', '.', '!', '?', '%', ';', '।']);
        number.contains(char::is_numeric) && !number.chars().all(char::is_numeric)
    };
    let is_sign = |word: &&str| !word.contains(char::is_alphanumeric) && *word != "%";
    words.iter().any(is_odd)
        || words.iter().any(|word| word.contains(char::is_numeric)) && words.iter().any(is_sign)
}

pub(crate) const fn keys(wanted: Wanted) -> Meaning {
    Meaning::Touch(Touch::Keys(Stroke::Wanted(wanted), 1))
}

pub(crate) const fn dial(dial: Dial) -> Meaning {
    Meaning::Do(Local::Adjust(dial))
}

pub(crate) const fn scroll(direction: Direction) -> Meaning {
    Meaning::Do(Local::Scroll(direction))
}

pub(crate) const fn window(position: Position) -> Meaning {
    Meaning::Do(Local::Arrange(position))
}

pub(crate) const fn plays(playing: Playing) -> Meaning {
    Meaning::Do(Local::Playing(playing))
}

/// Whether the pattern fits all the words. In a pattern, `a|b` is one of the two, and `[a|b]` can also be missing.
pub(crate) fn fits(pattern: &str, words: &[&str]) -> bool {
    let (first, rest) = pattern.split_once(' ').unwrap_or((pattern, ""));
    if first.is_empty() {
        return words.is_empty();
    }
    let inside = first.strip_prefix('[').and_then(|it| it.strip_suffix(']'));
    let is_one = |word: &str| inside.unwrap_or(first).split('|').any(|it| it == word);
    let (is_there, after) = match words.split_first() {
        Some((word, after)) => (is_one(word), after),
        None => (false, words),
    };
    is_there && fits(rest, after) || inside.is_some() && fits(rest, words)
}

/// What the words mean, if a pattern fits all of them.
pub(crate) fn found(said: &[Said], words: &[&str]) -> Option<Meaning> {
    let is_it = |(_, patterns): &&Said| patterns.iter().any(|it| fits(it, words));
    said.iter().find(is_it).map(|(meaning, _)| meaning.clone())
}

/// Why somebody wants it. People say that before the order or behind it, and it belongs to what they want: "I can't hear anything"
/// goes with "louder", and not with "close this".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    TooQuiet,
    /// Or they want silence for a call.
    TooLoud,
    TooSmall,
    TooBig,
    TooDark,
    TooBright,
    /// Something was closed that they still need.
    ByMistake,
}

impl Why {
    pub fn goes_with(self, meaning: &Meaning) -> bool {
        let is = |all: &[Meaning]| all.contains(meaning);
        match (self, meaning) {
            (Why::TooQuiet | Why::TooLoud, Meaning::Do(Local::Adjust(Dial::Volume(_)))) => true,
            (Why::TooDark | Why::TooBright, Meaning::Do(Local::Adjust(Dial::Brightness(_)))) => {
                true
            }
            (Why::TooQuiet, _) => is(&[dial(Dial::Louder), dial(Dial::SoundOn)]),
            // Not with the key that pauses and plays: the music could begin while the phone rings.
            (Why::TooLoud, _) => is(&[
                dial(Dial::Quieter),
                dial(Dial::SoundOff),
                plays(Playing::Stops),
            ]),
            (Why::TooSmall, _) => is(&[keys(Wanted::ZoomIn)]),
            (Why::TooBig, _) => is(&[keys(Wanted::ZoomOut)]),
            (Why::TooDark, _) => is(&[dial(Dial::Brighter), dial(Dial::LightMode)]),
            (Why::TooBright, _) => is(&[dial(Dial::Darker), dial(Dial::DarkMode)]),
            (Why::ByMistake, _) => is(&[keys(Wanted::ReopenTab)]),
        }
    }
}
