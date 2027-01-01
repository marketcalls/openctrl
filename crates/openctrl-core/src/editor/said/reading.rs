//! Cuts a sentence into its orders. Each part is read from its first to its last word, so nothing is left over that nobody
//! understood. Names and texts can hold "and" and even verbs, so a place to cut is right only if both sides of it make sense.

use super::phrase::{Now, Phrase, Reader, Sentence};
use super::words::{Mark, Word};
use super::{change, effect, part, picture, put, take, wider};
use crate::command::polite_before;
use crate::editor::{At, Order, Setting, Which};
use std::collections::HashSet;
use std::mem::discriminant;

/// What stands between two orders. With the last ones it is the more certain that there are two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Joint {
    Nothing,
    /// Only a verb, because nobody hears a comma: "put an arrow on Save copy it".
    Verb,
    And,
    Comma,
    /// A full stop, or "then".
    Then,
}

/// An order begins with one of these, and a name hardly goes on with them.
const VERBS: &str = "put|draw|write|hide|erase|copy|save|undo|redo|delete|remove|make|move|highlight|underline|crop|print|\
    close|blur|magnify|zoom|mirror|rotate|group|ungroup|add";
const THEN: &str =
    "and then|then|after that|and after that|afterwards|and afterwards|finally|and finally|next";
/// Longer sentences are told to somebody else.
pub(super) const MOST_WORDS: usize = 150;
/// One order has no more, unless a full stop or the end of the sentence says where it ends. Trying every length of a long sentence
/// would take seconds.
const LONGEST_ORDER: usize = 30;

/// What is between the word before this place and the next one.
pub(super) fn joint(p: Phrase) -> Joint {
    let all = p.until(p.sentence.words.len());
    if all.at == 0 || all.is_empty() {
        return Joint::Nothing;
    }
    let is_then = all.begins(THEN) && !all.begins("next to");
    match all.mark_before() {
        Mark::Stop => Joint::Then,
        _ if is_then => Joint::Then,
        Mark::Comma => Joint::Comma,
        Mark::Nothing if all.begins("and|plus") => Joint::And,
        // "Close this group": the last word is no second order.
        Mark::Nothing if all.begins(VERBS) && !all.from(all.at + 1).is_over() => Joint::Verb,
        Mark::Nothing => Joint::Nothing,
    }
}

/// Whether the rest of the sentence from here on is orders and nothing else.
pub(super) fn reads_on(p: Phrase) -> bool {
    // One word can be a part of a name, such as "Copy" in "the button Copy".
    let is_enough = joint(p) != Joint::Verb || p.sentence.words.len() > p.at + 1;
    is_enough && orders(p.sentence, p.at, after_a_mark(p.now)).is_some()
}

fn after_a_mark(now: Now) -> Now {
    Now {
        has_marks: true,
        is_chosen: true,
        ..now
    }
}

/// Everything from this word to the end, one order after the other. Nothing if any word of it is not understood.
pub(super) fn orders(sentence: &Sentence, from: usize, now: Now) -> Option<Vec<Order>> {
    if let Some(known) = sentence.read.borrow().get(&(from, now)) {
        return known.clone();
    }
    let found = cut(sentence, from, now);
    let mut read = sentence.read.borrow_mut();
    read.insert((from, now), found.clone());
    found
}

fn cut(sentence: &Sentence, from: usize, now: Now) -> Option<Vec<Order>> {
    let all = Phrase {
        sentence,
        at: from,
        end: sentence.words.len(),
        now,
        is_alone: from == 0,
    };
    let begins_anew = from > 0 && joint(all) == Joint::Then;
    let begin = Phrase {
        is_alone: from == 0 || begins_anew,
        ..without_joint(all)
    };
    if begin.is_empty() {
        return None;
    }
    // The longest part first. Then a comma in "in white, a little bigger" stays inside.
    (begin.at + 1..=begin.end).rev().find_map(|end| {
        let is_last = end == begin.end;
        let is_long = end - begin.at > LONGEST_ORDER;
        let may_end = match joint(begin.from(end)) {
            Joint::Nothing => false,
            Joint::Then => true,
            _ => !is_long,
        };
        if !is_last && !may_end {
            return None;
        }
        let mut found = one(begin.until(end))?;
        if !is_last {
            if can_be_a_name(begin, end) {
                return None;
            }
            let rest = orders(sentence, end, after(now, &found))?;
            found.extend(rest);
        }
        Some(found)
    })
}

pub(super) fn without_joint(mut p: Phrase) -> Phrase {
    if p.at > 0 {
        while !p.begins("next to") && p.eat("and|then|plus|also|after that|afterwards|finally|next")
        {
        }
    }
    p
}

/// What the next order finds after these.
fn after(now: Now, done: &[Order]) -> Now {
    let on_a_mark = Now {
        has_part: false,
        ..after_a_mark(now)
    };
    match done.last() {
        Some(
            Order::Put { .. }
            | Order::Set { .. }
            | Order::Move(..)
            | Order::Resize(..)
            | Order::Rotate(..)
            | Order::Repeat(..)
            | Order::Layer(..)
            | Order::Lift(_),
        ) => on_a_mark,
        Some(Order::Choose(which)) if *which != Which::Chosen => on_a_mark,
        Some(Order::Area(..) | Order::SameColor(..) | Order::Corners(_)) => Now {
            is_chosen: false,
            has_part: true,
            ..now
        },
        Some(Order::LetGo | Order::Delete(_)) => Now {
            is_chosen: false,
            has_part: false,
            ..now
        },
        _ => now,
    }
}

/// One order, or a few that belong together. All words have to fit, with or without "please" and the like before them.
fn one(p: Phrase) -> Option<Vec<Order>> {
    let mut p = p;
    loop {
        if let Some(found) = exactly(p) {
            return Some(found);
        }
        match polite_before(p.rest()) {
            0 => return None,
            more => p.at += more,
        }
    }
}

/// "Close" in "an arrow on Save and Close": one word, behind a name that has no article either.
fn can_be_a_name(begin: Phrase, end: usize) -> bool {
    let mut next = without_joint(begin.from(end));
    if joint(begin.from(end)) == Joint::Then || next.next().is_none() {
        return false;
    }
    let is_one_word = next.is_over() || joint(next) != Joint::Nothing;
    let is_large = begin.from(next.at - 1).begins_large();
    let before = begin.from(end.saturating_sub(2)).until(end);
    let is_behind_a_place = before.begins(
        "on|onto|to|at|around|hide|blur|mark|highlight|number|in|over|from|under|below|above|beside",
    );
    is_one_word
        && (is_large && !before.contains("it")
            || is_behind_a_place && !before.contains("it|this|that|them"))
}

/// Without "can you please" and the like.
pub(super) fn without_politeness(p: Phrase) -> Phrase {
    let mut p = without_joint(p);
    while !p.begins("next to")
        && let more @ 1.. = polite_before(p.rest())
    {
        p.at += more;
    }
    p
}

/// "Increase the contrast" is "more contrast", and "lower it" is something else.
fn increase(mut p: Phrase) -> Option<Vec<Order>> {
    let way = p.one_of(&[
        ("increase|raise", "more"),
        ("decrease|lower|reduce", "less"),
    ])?;
    p.eat("the").then_some(())?;
    let first = p.word()?;
    let way = Word {
        plain: way.into(),
        place: first.place.start..first.place.start,
        mark: Mark::Nothing,
    };
    let words = [way].into_iter().chain(p.rest().iter().cloned());
    let sentence = Sentence::of(words.collect(), p.sentence);
    exactly(Phrase {
        is_alone: p.is_alone,
        ..sentence.all(p.now)
    })
}

/// Whoever reads the more certain words comes first.
fn exactly(p: Phrase) -> Option<Vec<Order>> {
    const READERS: [Reader; 9] = [
        wider::read,
        effect::read,
        picture::read,
        part::read,
        change::read,
        put::read,
        change::looks,
        take::read,
        increase,
    ];
    let found = READERS.iter().find_map(|read| read(p))?;
    (!found.is_empty() && found.iter().all(is_possible)).then_some(found)
}

/// "Red and blue" is no color. What is said twice needs somebody who thinks about it.
fn agree<'s, T: 's>(settings: impl Iterator<Item = &'s T>) -> bool {
    let mut kinds = HashSet::new();
    let mut settings = settings;
    settings.all(|setting| kinds.insert(discriminant(setting)))
}

/// "From Save to Save" is nothing, and neither is an order about no mark at all.
fn is_possible(order: &Order) -> bool {
    match order {
        Order::Put {
            at: At::FromTo(from, to) | At::Between(from, to),
            ..
        } => from != to,
        Order::Put { settings, .. } | Order::Set { settings, .. } => agree(
            settings
                .iter()
                .filter(|it| !matches!(it, Setting::Shadow(_))),
        ),
        Order::Effect(_, settings) => agree(settings.iter()),
        Order::Delete(Which::Numbers(all)) | Order::Choose(Which::Numbers(all)) => !all.is_empty(),
        _ => true,
    }
}
