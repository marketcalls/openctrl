//! Cuts a sentence into its orders, as the editor for pictures does. Each part is read from its first to its last word, so nothing
//! is left over that nobody understood.

use super::{Seen, cut, hide, keep, look, sound, watch};
use crate::command::polite_before;
use crate::editor::said::phrase::{Phrase, Sentence};
use crate::editor::said::words::Mark;
use crate::film::Order;
use std::cell::RefCell;
use std::collections::HashMap;

/// Longer sentences are told to somebody else.
pub(super) const MOST_WORDS: usize = 100;
/// One order has no more words, unless a name is in it.
const LONGEST_ORDER: usize = 30;

/// An order begins with one of these, and nobody hears a comma: "cut that out save it".
const VERBS: &str = "cut|trim|remove|delete|mute|unmute|hide|show|play|pause|save|copy|undo|redo|bring|make|turn|go to|jump to|\
    start at|end at|put|move|keep only";
const THEN: &str =
    "and then|then|after that|and after that|afterwards|and afterwards|finally|and finally|next";

/// What an order finds that was said before it.
#[derive(Clone, Copy)]
pub(super) struct Now<'a> {
    pub seen: &'a Seen,
    pub before: Before,
    pub read: &'a RefCell<Known>,
}

/// The orders from a word on, so that nothing of a sentence is read twice. Without it a long one takes hours, because each "and"
/// could end a name.
pub(super) type Known = HashMap<(usize, Before), Option<Vec<Order>>>;

/// What the order before was about, because the next one leaves that out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Before {
    Nothing,
    /// So "it" is the camera: "make the camera smaller and put it bottom left".
    Camera,
    /// "Cut out the first five seconds and the last five seconds".
    Cut,
}

impl Before {
    fn of(order: Option<&Order>) -> Before {
        match order {
            Some(
                Order::Camera(_)
                | Order::CameraIn(_)
                | Order::CameraTo(_)
                | Order::CameraSize(_)
                | Order::CameraForm(_),
            ) => Before::Camera,
            Some(Order::CutOut(_) | Order::TrimStart(_) | Order::TrimEnd(_)) => Before::Cut,
            _ => Before::Nothing,
        }
    }
}

/// Reads the whole of an order, or nothing.
pub(super) type Reader = fn(Phrase, Now) -> Option<Vec<Order>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joint {
    Nothing,
    Verb,
    And,
    Comma,
    Then,
}

/// What is between the word before this place and the next one.
fn joint(p: Phrase) -> Joint {
    let all = p.until(p.sentence.words.len());
    if all.at == 0 || all.is_empty() {
        return Joint::Nothing;
    }
    match all.mark_before() {
        Mark::Stop => Joint::Then,
        _ if all.begins(THEN) => Joint::Then,
        Mark::Comma => Joint::Comma,
        Mark::Nothing if all.begins("and|plus") => Joint::And,
        Mark::Nothing if all.begins(VERBS) => Joint::Verb,
        Mark::Nothing => Joint::Nothing,
    }
}

fn without_joint(mut p: Phrase) -> Phrase {
    while p.at > 0 && p.eat("and|then|plus|also|after that|afterwards|finally|next") {}
    p
}

/// Whether the rest of the sentence from here on is orders and nothing else. Then a name has ended.
pub(super) fn reads_on(p: Phrase, now: Now) -> bool {
    joint(p) != Joint::Nothing && orders(p.sentence, p.at, now).is_some()
}

/// Whether something else is wanted from here on, even if nobody here knows what: "and cut out the boring bit".
pub(super) fn wants_more(p: Phrase) -> bool {
    let is_joint = !matches!(joint(p), Joint::Nothing | Joint::Verb);
    is_joint && without_joint(p).begins(VERBS)
}

/// Everything from this word to the end, one order after the other. Nothing if any word of it is not understood.
pub(super) fn orders(sentence: &Sentence, from: usize, now: Now) -> Option<Vec<Order>> {
    let place = (from, now.before);
    if let Some(known) = now.read.borrow().get(&place) {
        return known.clone();
    }
    let found = divided(sentence, from, now);
    now.read.borrow_mut().insert(place, found.clone());
    found
}

fn divided(sentence: &Sentence, from: usize, now: Now) -> Option<Vec<Order>> {
    let all = sentence.all(sentence.now());
    let begin = without_joint(Phrase {
        is_alone: from == 0 || joint(all.from(from)) == Joint::Then,
        ..all.from(from)
    });
    if begin.is_empty() {
        return None;
    }
    // The longest part first. So "bottom left" in "the camera smaller, bottom left" stays with the camera.
    (begin.at + 1..=begin.end).rev().find_map(|end| {
        let is_last = end == begin.end;
        let may_end = match joint(begin.from(end)) {
            Joint::Nothing => false,
            Joint::Then => true,
            _ => end - begin.at <= LONGEST_ORDER,
        };
        if !is_last && !may_end {
            return None;
        }
        let mut found = one(begin.until(end), now)?;
        if !is_last {
            let next = Now {
                before: Before::of(found.last()),
                ..now
            };
            found.extend(orders(sentence, end, next)?);
        }
        Some(found)
    })
}

/// One order, or a few that belong together, with or without "please" and the like before them.
fn one(p: Phrase, now: Now) -> Option<Vec<Order>> {
    let mut p = p;
    loop {
        if let Some(found) = exactly(p, now) {
            return Some(found);
        }
        match polite_before(p.rest()) {
            0 => return None,
            more => p.at += more,
        }
    }
}

/// Whoever reads the more certain words comes first.
fn exactly(p: Phrase, now: Now) -> Option<Vec<Order>> {
    const READERS: [Reader; 6] = [
        keep::read,
        sound::read,
        look::read,
        hide::read,
        cut::read,
        watch::read,
    ];
    READERS.iter().find_map(|read| read(p, now))
}

/// Whether a thing of the video is to be in it: "without the camera", "turn the camera off", "the camera back on".
pub(super) fn on_or_off(mut p: Phrase, mut thing: impl FnMut(&mut Phrase) -> bool) -> Option<bool> {
    const OFF: &str = "without|no|hide|remove|turn off|switch off|take out|take away|delete|get rid of|dont show|do not show|\
        leave out|cut out|drop|lose|disable|i dont want|i do not want|leave away";
    const ON: &str = "with|show|turn on|switch on|bring back|add|put in|put back|i want|enable|include|show me|give me back|\
        unhide|i want to see";
    const OFF_BEHIND: &str = "off|away|out|gone|off again|not";
    const ON_BEHIND: &str = "on|back|in|on again|back on|back in";
    const PLACE: &str = "in the video|from the video|out of the video|at all|completely|in it|from it|altogether|again";
    let before = p.one_of(&[(OFF, false), (ON, true)]);
    if before.is_none() {
        p.skip("turn|switch|put|bring|take");
    }
    thing(&mut p).then_some(())?;
    p.skip("is|should be|must be|shall be");
    let behind = p.one_of(&[(OFF_BEHIND, false), (ON_BEHIND, true)]);
    p.skip(PLACE);
    let is_on = match (before, behind) {
        (Some(only), None) | (None, Some(only)) => only,
        // "With the camera off".
        (Some(true), Some(behind)) => behind,
        (Some(false), Some(false)) => false,
        _ => return None,
    };
    p.over(is_on)
}
