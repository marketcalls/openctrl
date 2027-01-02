//! Who only tells of slides orders none: "I have to make a presentation tomorrow", "get Kim to make a presentation". The next words
//! may be "read me the page about tea", and what stands there may not decide that slides are made.

use super::super::{ADVERBS, Gap, Request, WEEKDAYS, is_in};

/// How a verb is meant that is no "don't".
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Meant {
    Now,
    /// By themselves, or later. "Make it" can still follow.
    Told,
    /// Somebody else is to do it, or it is only noted.
    Nothing,
}

impl Request {
    /// For whom and when the verb at this place is meant.
    pub(super) fn is_meant(&self, verb: usize) -> Meant {
        const NOTES: &str = "add put note enter schedule type search google say";
        if is_in(NOTES, self.before(verb)) {
            return Meant::Nothing;
        }
        let mut first = verb;
        while is_in(ADVERBS, self.before(first)) {
            first -= 1;
        }
        let is_to = self.before(first) == "to";
        if is_to && self.is_for_somebody(first - 1) {
            return Meant::Nothing;
        }
        let word = |back: usize| match first.checked_sub(back) {
            Some(at) => self.before(at + 1),
            None => "",
        };
        // "To" stands between the verb and these, and not behind "must".
        let (leads, who) = if is_to { (word(2), 3) } else { (word(1), 2) };
        let is_plan = match leads {
            "learn" | "learning" | "practice" | "going" | "plan" | "planning" | "planned"
            | "hope" | "hoping" | "trying" | "about" | "used" | "hate" | "ready" => is_to,
            // "I would like to" is a wish.
            "like" | "love" => is_to && !is_in("would id wed", word(who)),
            "have" | "need" | "got" | "want" | "ought" => is_to && self.is_for_later(verb),
            "must" | "should" => self.is_for_later(verb),
            _ => false,
        };
        if is_plan { Meant::Told } else { Meant::Now }
    }

    /// "Get Kim to make a presentation", "I want them to". `to` is the place of the "to".
    fn is_for_somebody(&self, to: usize) -> bool {
        const WANTS: &str = "get want need expect have allow invite";
        const OPENCTRL: &str = "you openctrl it this that ai computer app assistant us";
        const PEOPLE: &str = "team class friend brother sister son daughter wife husband boss colleague teacher students kids";
        let who = self.before(to);
        let Some(at) = to.checked_sub(1).filter(|_| !who.is_empty()) else {
            return false;
        };
        let wants = self.before(at);
        let is_one = is_in(WANTS, wants) && !is_in(OPENCTRL, who);
        let is_theirs = is_in("my our the their his her", wants) && is_in(PEOPLE, who);
        is_one || is_theirs && at > 1 && is_in(WANTS, self.before(at - 1))
    }

    /// "Tomorrow", "next week", "on Monday". With a subject "for Monday" only says until when it is needed.
    fn is_for_later(&self, verb: usize) -> bool {
        const DAYS: &str = "tomorrow tonight week weekend month later soon someday";
        let end = self.end(verb, Gap::Stop);
        let is_day = |at: &usize| {
            let word = self.text(*at);
            is_in(DAYS, word) || is_in(WEEKDAYS, word)
        };
        let Some(day) = (verb + 1..end).find(is_day) else {
            return false;
        };
        let mut first = day;
        while is_in("next this the coming", self.before(first)) {
            first -= 1;
        }
        let has_subject = (verb + 1..day)
            .any(|at| is_in("about on regarding covering", self.text(at)) && at + 1 < first);
        !(has_subject && is_in("for by until before", self.before(first)))
    }
}
