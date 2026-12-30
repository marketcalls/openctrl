//! "Send it tomorrow", "at nine send it to Kim": when something is to be done, if not now.

use super::wait::{IT, LITTLE};
use super::{Gap, Request, SAME_VERBS, is_in};
use crate::answer::one_number;

pub(in crate::safety) const WEEKDAYS: &str =
    "monday tuesday wednesday thursday friday saturday sunday";
const MONTHS: &str =
    "january february march april may june july august september october november december";
const PART_OF_DAY: &str = "morning afternoon evening night";
const UNITS: &str = "minute minutes hour hours day days week weeks month months";
const ORDINALS: &str = "first second third fourth fifth sixth seventh eighth ninth tenth eleventh twelfth thirteenth fourteenth \
                        fifteenth sixteenth seventeenth eighteenth nineteenth twentieth thirtieth";
/// They belong to a time, but none ends with them.
const SMALL: &str =
    "to in the at on around about after over a an of this next every each past few couple";
const WORDS: &str =
    "tomorrow tonight today noon midnight weekend year half quarter oclock am pm sharp thing";
/// "After lunch"
const MEALS: &str = "lunch dinner breakfast work";
/// Whatever can follow the time of an order. "Next week plan" and "the 2nd page" are things.
const GOES_ON: &str = "to with from by via for and but or because so if when unless thanks thank please then also as since \
                       while using instead not";

impl Request {
    /// "Tomorrow at nine" in "send it tomorrow at nine", for the last order with one of these verbs. The mail "from Friday" and the
    /// plan "for tomorrow" name no time for it.
    pub(in crate::safety) fn another_time(&self, verbs: &str) -> Option<String> {
        let mut time = None;
        for at in 0..self.words.len() {
            if is_in(verbs, self.bare(at)) && self.is_told(at) == Some(true) {
                time = self.time_before(at).or_else(|| self.time_behind(at));
            }
        }
        let (from, to) = time?;
        let words: Vec<_> = (from..to).map(|at| self.text(at)).collect();
        Some(words.join(" "))
    }

    /// "On Friday, please send the report"
    fn time_before(&self, verb: usize) -> Option<(usize, usize)> {
        const ASKS: &str = "you can could would will i want need to we";
        let is_little = |at: usize| is_in(LITTLE, self.text(at)) || is_in(ASKS, self.text(at));
        let mut all = self.start(verb, Gap::Stop)..verb;
        let from = all.find(|&at| !is_in(LITTLE, self.text(at)))?;
        let end = self.end(from, Gap::Comma).min(verb);
        let is_when = |&to: &usize| {
            self.is_a_time(from, to) && self.is_request(from) && (to..verb).all(is_little)
        };
        let to = (from + 1..=end).rev().find(is_when)?;
        Some((from, to))
    }

    fn time_behind(&self, verb: usize) -> Option<(usize, usize)> {
        let end = self.next_order(verb, self.end(verb, Gap::Comma));
        let ends = |from: usize| {
            let is_end = |&to: &usize| {
                self.is_a_time(from, to) && (to >= end || is_in(GOES_ON, self.text(to)))
            };
            (from + 1..=end).rev().find(is_end)
        };
        let mut all = verb + 1..end;
        all.find_map(|from| {
            let is_when = self.is_request(from) && self.belongs_to_the_order(verb, from);
            Some((from, ends(from).filter(|_| is_when)?))
        })
    }

    /// "Send it to Kim and call Sam tomorrow" speaks of the call.
    fn next_order(&self, verb: usize, end: usize) -> usize {
        const DOES: &str = "call ring phone remind open play set make book order buy write add close show tell ask send share pay \
                            delete remove schedule plan create start check read wait come go";
        let joins = |&at: &usize| {
            is_in("and then", self.text(at)) && is_in(DOES, self.after(at)) && at > verb + 1
        };
        (verb + 1..end).find(joins).unwrap_or(end)
    }

    fn is_a_time(&self, from: usize, to: usize) -> bool {
        let rest = || (from + 1..to).map(|at| self.text(at));
        let has = |list: &str| rest().any(|word| is_in(list, word));
        let next = if from + 1 < to {
            self.text(from + 1)
        } else {
            ""
        };
        let begins = match self.text(from) {
            "tomorrow" | "tonight" => true,
            "today" => is_in(PART_OF_DAY, next) || is_in("at around after", next),
            "on" => {
                has(WEEKDAYS) || has(MONTHS) || has("tomorrow weekend") || rest().any(is_ordinal)
            }
            "at" | "around" | "about" | "after" | "over" => {
                let is_clock = || rest().any(|word| is_clock(word) || word == "quarter");
                has("noon midnight weekend")
                    || self.text(from) != "over" && is_clock()
                    || self.text(from) == "after" && is_in(MEALS, next)
            }
            "in" => has(UNITS) || has(MONTHS) || next == "the" && has(PART_OF_DAY),
            "next" => is_in(WEEKDAYS, next) || is_in("week month year weekend", next),
            "every" | "each" => {
                is_in(WEEKDAYS, next) || is_in(PART_OF_DAY, next) || is_in(UNITS, next)
            }
            // "This morning" can be now.
            "this" => is_in(WEEKDAYS, next) || is_in("afternoon evening weekend", next),
            "the" => next == "day" && has("tomorrow"),
            word => is_in(WEEKDAYS, word),
        };
        let is_part = |at: usize| {
            let word = self.text(at);
            let lists = [WEEKDAYS, MONTHS, PART_OF_DAY, UNITS, SMALL, WORDS];
            lists.iter().any(|list| is_in(list, word))
                || is_clock(word)
                || is_ordinal(word)
                || is_in(MEALS, word) && self.before(at) == "after"
        };
        begins && (from..to).all(is_part) && !is_in(SMALL, self.text(to - 1))
    }

    /// Whether a time at this place says when to do it. It can also be a part of what the order is about.
    fn belongs_to_the_order(&self, verb: usize, at: usize) -> bool {
        let before = self.before(at);
        let mut between = verb + 1..at;
        // "By tomorrow" can be now, and so can "today or tomorrow".
        let can_be_now = is_in("by until till before since last", before)
            || between.clone().any(|it| self.text(it) == "now")
            || before == "or" && between.clone().any(|it| self.text(it) == "today");
        if can_be_now {
            return false;
        }
        if is_in(IT, self.after(verb)) {
            return true;
        }
        // "Delete the meetings on Friday" says which ones.
        let is_theirs = is_in("for from of in about the", before);
        if is_theirs || is_in(SAME_VERBS[0], self.text(verb)) {
            return false;
        }
        let is = |list: &'static str| move |it: &usize| is_in(list, self.text(*it));
        match self.bare(verb) {
            "pay" | "transfer" => true,
            // "A ticket to Pune on Friday"
            "buy" | "purchase" => !between.any(|it| is("for to from in at with of about")(&it)),
            _ => {
                let says = |it: usize| {
                    self.text(it) == "that"
                        || self.text(it) == "see" && self.after(it) == "you"
                        || self.is_small_sentence(it)
                };
                if between.clone().any(says) {
                    return false;
                }
                // "The agenda for the meeting tomorrow", but not "the agenda for the meeting to Kim tomorrow"
                let last = between.rfind(is("for from of in about with at on regarding to"));
                match last {
                    Some(to) if self.text(to) == "to" => self.is_somebody(to + 1),
                    last => last.is_none(),
                }
            }
        }
    }

    /// "Kim", "my boss" and "the team", but not "the party"
    fn is_somebody(&self, at: usize) -> bool {
        const PEOPLE: &str = "team group class boss manager teacher landlord landlady family neighbor neighbour neighbors neighbours \
                              parents friends colleagues accountant client customer customers clients doctor lawyer bank office \
                              others address number";
        !is_in("the a an", self.text(at)) || is_in(PEOPLE, self.after(at))
    }
}

/// "Nine", "9", "9am"
fn is_clock(word: &str) -> bool {
    let bare = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let has_unit = !bare.is_empty() && is_in("am pm h", &word[bare.len()..]);
    one_number(word).is_some() || has_unit && one_number(bare).is_some()
}

/// "5th", "fifth"
fn is_ordinal(word: &str) -> bool {
    let bare = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let is_day = || bare.parse().is_ok_and(|day: u32| (1..=31).contains(&day));
    is_in(ORDINALS, word) || is_in("st nd rd th", &word[bare.len()..]) && is_day()
}
