//! A few words of a sentence that are read from left to right. Whoever does not understand them gives back nothing, and then
//! somebody else tries the same words from the start.

use super::words::{Mark, Word, words};
use super::{Order, Seen};
use crate::command::thanks_after;
use std::cell::RefCell;
use std::collections::HashMap;

/// Reads the whole of an order, or nothing.
pub(super) type Reader = fn(Phrase) -> Option<Vec<Order>>;

/// The orders that begin at a word, for each that was asked about.
type Known = HashMap<(usize, Now), Option<Vec<Order>>>;

/// All that was said, and what is known about it.
pub(crate) struct Sentence<'a> {
    pub text: &'a str,
    pub words: Vec<Word>,
    pub seen: &'a Seen,
    /// What the rest means from a word on, so that nothing is read twice.
    pub(super) read: RefCell<Known>,
}

/// What an order finds. In "put an arrow on Save and make it blue" the arrow is there when the second one is carried out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Now {
    /// There is a mark on the picture.
    pub has_marks: bool,
    /// "It" is a mark.
    pub is_chosen: bool,
    /// "It" is a part of the picture.
    pub has_part: bool,
}

/// It changes nothing about what somebody wants, wherever it stands.
const SMALL: [&str; 9] = [
    "just", "please", "now", "kindly", "really", "also", "actually", "again", "instead",
];

impl<'a> Sentence<'a> {
    pub fn new(text: &'a str, seen: &'a Seen) -> Sentence<'a> {
        Sentence {
            text,
            words: words(text),
            seen,
            read: RefCell::default(),
        }
    }

    /// The same sentence with other words, as if they had been said.
    pub fn of(words: Vec<Word>, like: &Sentence<'a>) -> Sentence<'a> {
        Sentence {
            words,
            read: RefCell::default(),
            ..*like
        }
    }

    /// From the first to the last word.
    pub fn all(&self, now: Now) -> Phrase<'_> {
        Phrase {
            sentence: self,
            at: 0,
            end: self.words.len(),
            now,
            is_alone: true,
        }
    }

    pub fn now(&self) -> Now {
        Now {
            has_marks: self.seen.marks > 0,
            is_chosen: self.seen.is_chosen,
            has_part: self.seen.has_part,
        }
    }
}

/// Some of its words that follow each other. A copy goes its own way, so trying something costs nothing.
#[derive(Clone, Copy)]
pub(crate) struct Phrase<'a> {
    pub sentence: &'a Sentence<'a>,
    pub at: usize,
    pub end: usize,
    pub now: Now,
    /// It is all that was said, or all between two full stops. Only then is "arrow" more than a part of something else.
    pub is_alone: bool,
}

impl<'a> Phrase<'a> {
    pub fn rest(&self) -> &'a [Word] {
        &self.sentence.words[self.at.min(self.end)..self.end]
    }

    pub fn is_empty(&self) -> bool {
        self.at >= self.end
    }

    /// Nothing more than "please" and "thank you" is left.
    pub fn is_over(&self) -> bool {
        let mut rest = self.rest();
        while !rest.is_empty() {
            match thanks_after(rest) {
                Some(after) => rest = &rest[..rest.len() - after],
                None if SMALL.contains(&rest[rest.len() - 1].as_ref()) => {
                    rest = &rest[..rest.len() - 1];
                }
                None => return false,
            }
        }
        true
    }

    /// Gives this if nothing more was said.
    pub fn over<T>(&self, it: T) -> Option<T> {
        self.is_over().then_some(it)
    }

    pub fn word(&self) -> Option<&'a Word> {
        self.rest().first()
    }

    pub fn plain(&self) -> &'a str {
        self.word().map_or("", |word| word.plain.as_str())
    }

    /// The next word, whatever it is.
    pub fn next(&mut self) -> Option<&'a Word> {
        let word = self.word()?;
        self.at += 1;
        Some(word)
    }

    /// Goes past one of these if it comes next: "next to|beside". The longest one counts.
    pub fn eat(&mut self, any: &str) -> bool {
        if let Some(length) = longest(any, self.rest()) {
            self.at += length;
            return true;
        }
        let mut later = *self;
        // A small word in between, as in "make it please red".
        while SMALL.contains(&later.plain()) {
            later.at += 1;
        }
        let found = longest(any, later.rest()).filter(|_| later.at > self.at);
        if let Some(length) = found {
            self.at = later.at + length;
        }
        found.is_some()
    }

    /// The same if it says nothing by itself, such as "the".
    pub fn skip(&mut self, any: &str) {
        self.eat(any);
    }

    pub fn begins(mut self, any: &str) -> bool {
        self.eat(any)
    }

    pub fn begins_with_quotes(&self) -> bool {
        self.word().is_some_and(Word::is_quoted)
    }

    /// Whether one of these single words is somewhere in it.
    pub fn contains(&self, any: &str) -> bool {
        let mut rest = self.rest().iter();
        rest.any(|word| any.split('|').any(|known| known == word.plain))
    }

    /// What the next words stand for. The longest name counts, so "question mark" is no "question".
    pub fn one_of<T: Clone>(&mut self, known: &[(&str, T)]) -> Option<T> {
        let mut best: Option<(Phrase<'a>, &T)> = None;
        for (names, it) in known {
            let mut after = *self;
            if after.eat(names) && best.is_none_or(|(best, _)| after.at > best.at) {
                best = Some((after, it));
            }
        }
        let (after, it) = best?;
        *self = after;
        Some(it.clone())
    }

    /// Goes past what is read here, or stays if nothing is.
    pub fn read<T>(&mut self, read: impl FnOnce(&mut Phrase<'a>) -> Option<T>) -> Option<T> {
        let mut after = *self;
        let it = read(&mut after)?;
        *self = after;
        Some(it)
    }

    pub fn from(&self, at: usize) -> Phrase<'a> {
        Phrase { at, ..*self }
    }

    /// It can also reach further than this phrase, but never behind the last word.
    pub fn until(&self, end: usize) -> Phrase<'a> {
        let end = end.min(self.sentence.words.len());
        Phrase { end, ..*self }
    }

    /// The sign behind the word before this one.
    pub fn mark_before(&self) -> Mark {
        let before = self.at.checked_sub(1);
        before.map_or(Mark::Nothing, |at| self.sentence.words[at].mark)
    }

    /// On a button, "From" and "To" are names. Within a sentence, only a name begins with a large letter.
    pub fn begins_large(&self) -> bool {
        let said = self.until(self.at + 1).said();
        self.at > 0 && said.starts_with(char::is_uppercase)
    }

    /// The words as they were said, with everything between them.
    pub fn said(&self) -> &'a str {
        match (self.rest().first(), self.rest().last()) {
            (Some(first), Some(last)) => &self.sentence.text[first.place.start..last.place.end],
            _ => "",
        }
    }

    pub fn skip_and(&mut self) {
        self.skip("and");
    }
}

/// How many words the longest of these has that the rest begins with. It is asked thousands of times for one sentence, so it
/// compares bytes, and most names end with their first word.
fn longest(any: &str, rest: &[Word]) -> Option<usize> {
    let first = rest.first()?.plain.as_bytes();
    let length = |known: &[u8]| {
        if !known.starts_with(first) {
            return None;
        }
        let mut words = rest.iter();
        let mut all = known.split(|byte| *byte == b' ');
        let fits = all.all(|known| {
            let word = words.next();
            word.is_some_and(|word| word.plain.as_bytes() == known)
        });
        fits.then(|| rest.len() - words.len())
    };
    let names = any.as_bytes().split(|byte| *byte == b'|');
    names.filter_map(length).max()
}
