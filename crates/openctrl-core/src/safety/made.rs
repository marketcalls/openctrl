//! What a command made. "Undo that" right after it is an order to delete that again, and nothing else.

use super::names;
use super::ordered::{About, Request, Verbs, is_in};

const MAKES: Verbs = Verbs {
    all: "make, create, add, book, schedule, plan, arrange, set up",
    on_buttons: "",
    weak: "",
    about: About::Anything,
    can_wait: false,
};
const BEGINS: &str = "make create add book schedule plan arrange up";
const DELETES: Verbs = Verbs {
    all: "delete, remove, erase, clear, empty, cancel, trash",
    ..MAKES
};
/// Only one of them. Whoever made three did not say which one is wrong.
const THINGS: &str = "appointment meeting event call reminder alarm timer task entry birthday folder note document contact list \
                      group album playlist label tag bookmark";
/// "Make the text bold" makes nothing, and neither does "make sure".
const IS_THERE: &str = "the my this that it these those our his her their its sure";
const SEVERAL: &str = "each every all both some several many copy duplicate";
/// What comes then says where or when it is.
const WHERE: &str =
    "in on at to into onto from under inside of by before after until till next beside";
const WHAT: &str = "called named titled with for about saying";
const ENDS: &str = "and then but so";
const TELLS_NOTHING: &str = "a an the my me us our new another please one two three four five six seven eight nine ten eleven \
                             twelve half past quarter am pm oclock clock hour hours minute minutes today tomorrow tonight \
                             morning afternoon evening noon midnight night day week weekend month year monday tuesday \
                             wednesday thursday friday saturday sunday january february march april may june july august \
                             september october november december";

/// The words that tell the new thing from others, such as "Sam" in "make an appointment with Sam at three". Empty if nothing was
/// made or if nothing tells which.
pub(super) fn what_was_made(before: &str) -> Vec<String> {
    let request = Request::of(before);
    if !request.orders(&MAKES) || request.orders(&DELETES) {
        return Vec::new();
    }
    let words = names::read(before).words;
    let mut begins = (0..words.len()).filter(|&at| is_in(BEGINS, &words[at]));
    let made = begins.find_map(|at| thing(&words[at + 1..]));
    made.unwrap_or_default()
}

/// With what stands behind the verb. Nothing if that is no new thing.
fn thing(words: &[String]) -> Option<Vec<String>> {
    const MOST_BEFORE: usize = 4;
    let is_other = |word: &String| {
        [IS_THERE, SEVERAL, WHERE, ENDS]
            .iter()
            .any(|list| is_in(list, word))
    };
    let at = words.iter().position(|word| is_in(THINGS, word))?;
    let (before, behind) = (&words[..at], &words[at + 1..]);
    if at > MOST_BEFORE || before.iter().any(is_other) {
        return None;
    }
    let mut telling: Vec<_> = before.iter().collect();
    let mut says_what = true;
    for word in behind.iter().take_while(|word| !is_in(ENDS, word)) {
        match word {
            word if is_in(SEVERAL, word) => return None,
            word if is_in(WHERE, word) => says_what = false,
            word if is_in(WHAT, word) => says_what = true,
            word if says_what => telling.push(word),
            _ => {}
        }
    }
    let tells = |word: &&String| {
        !is_in(TELLS_NOTHING, word) && !is_in(THINGS, word) && !word.contains(char::is_numeric)
    };
    Some(telling.into_iter().filter(tells).cloned().collect())
}
