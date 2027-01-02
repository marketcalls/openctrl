//! Slides that are ordered while the editor is in front. They are no part of the picture, and nobody has to leave the editor to order
//! them. But the picture can go onto one: "put it on slide 2". The same holds for a video in the window for cutting.

use super::further::{IT, Named, is_and};
use super::phrase::{Phrase, Sentence};
use super::reading::MOST_WORDS;
use super::words::{Mark, Word};
use super::{Seen, indian};
use crate::indian::slides::gets_this;
use crate::safety::{Slides, slides_ordered};
use crate::spoken::begin_of;

/// What the editor draws. A picture can show a presentation, and with one of these, a slide is a place in the picture: "an arrow to
/// slide 2".
const MARKS: &str = "arrow|arrows|box|boxes|circle|circles|line|lines|bubble|bubbles|marker|symbol|shape|shapes|magnifier|lens|\
    spotlight|watermark|frame|border|label|text|texts";
const WRITES: &str = "write|type";
const POLITE: &str = "please|now|then|also|just|can you|could you";

const WITH: &str = "with|from|of|about|using|showing|including|out of|for";
const PUTS: &str = "put|add|insert|place|use|paste|drop|set|include";
const ONTO: &str = "on|onto|in|into|to|as|for|behind|under|below|beside|next to";
const MOVES: &str = "move|copy|drag|take|bring";
const TO: &str = "to|onto|into";

/// Whether somebody orders a presentation or a change of one, and nothing that stands in the picture.
pub(super) fn are_ordered(text: &str) -> bool {
    let seen = Seen::default();
    let text = begin_of(text, MOST_WORDS);
    let sentence = Sentence::new(text, &seen);
    let mut all = sentence.all(sentence.now());
    while all.eat(POLITE) {}
    match slides_ordered(text) {
        Slides::Nothing => false,
        // "Write slide 2 at the top" is a text, and "write a presentation" is none.
        Slides::Changes => !all.begins(WRITES) && !names_a_mark(text, all),
        Slides::Makes => true,
    }
}

fn names_a_mark(text: &str, all: Phrase) -> bool {
    let is_named = |all: Phrase| all.contains(MARKS);
    let seen = Seen::default();
    let in_english = || indian::in_english(text);
    is_named(all)
        || in_english().is_some_and(|text| {
            let sentence = Sentence::new(&text, &seen);
            is_named(sentence.all(sentence.now()))
        })
}

/// Whether the sentence from `words` on begins with an order for slides, and what is in front belongs on them: a picture, or a video.
/// `it` is how people call that.
pub(super) fn get_it(text: &str, words: &[Word], it: &Named) -> bool {
    if words.len() > MOST_WORDS {
        return false;
    }
    let mut parts = parts(words);
    let said = |part: &[Word]| said(text, part);
    let are_ordered = |part: &[Word]| said(part).is_some_and(are_ordered);
    let Some(first) = parts.next().filter(|part| are_ordered(part)) else {
        return false;
    };
    let goes_along = |part: &[Word], may_be_it: bool| {
        said(part).is_some_and(|said| speaks_of(it, said, part, may_be_it))
    };
    goes_along(first, true) || parts.any(|part| goes_along(part, are_ordered(part)))
}

/// These words as they stand in the text.
pub(super) fn said<'a>(text: &'a str, words: &[Word]) -> Option<&'a str> {
    let (first, last) = (words.first()?, words.last()?);
    text.get(first.place.start..last.place.end)
}

/// Between the words that join two orders.
pub(super) fn parts(words: &[Word]) -> impl Iterator<Item = &[Word]> {
    let ends = |word: &Word| word.mark != Mark::Nothing;
    let sentences = words.split_inclusive(ends);
    let parts = sentences.flat_map(|sentence| sentence.split(is_and));
    parts.filter(|part| !part.is_empty())
}

/// Whether the one in front is meant, and no other one. "It" can also be the presentation, and `may_be_it` says that it is not.
fn speaks_of(one: &Named, said: &str, words: &[Word], may_be_it: bool) -> bool {
    let seen = Seen::default();
    let sentence = Sentence::new(said, &seen);
    let all = sentence.all(sentence.now());
    let ends = |p: Phrase| p.is_empty() || p.begins(ONTO) || p.begins("and|now|please|too");
    let in_english = (all.at..all.end).any(|at| {
        let mut p = all.from(at);
        if p.eat(WITH) {
            let (mut it, mut named) = (p, p);
            // "The video that we made there" is another one.
            return named.eat(one.english) && !named.begins("of|that|which|from|where")
                || may_be_it && it.eat(IT) && ends(it);
        }
        let to = match () {
            () if p.eat(PUTS) => ONTO,
            () if p.eat(MOVES) => TO,
            () => return false,
        };
        let is_named = p.eat(one.english) || may_be_it && p.eat(IT);
        is_named && p.begins(to)
    });
    let words: Vec<_> = words.iter().map(|word| word.plain.as_str()).collect();
    in_english || gets_this(&words, one.begins, one.is_only_one, may_be_it)
}
