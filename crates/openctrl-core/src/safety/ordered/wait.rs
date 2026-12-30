//! What a request puts off, leaves to the person or ends before the last step. Whoever wants no questions has only these words
//! to hold something back.

use super::{
    BEFORE_AN_ORDER, Begins, DESCRIBES, FORBIDS, Gap, HANDLES, MODALS, OBJECTS, POINTS, PRESSES,
    Request, SAME_VERBS, SUBJECTS, TELLS, WRITES, Within, is_in,
};

use crate::answer::one_number;

const THINGS_SENT: &str =
    "send submit post publish share forward pay buy order book reserve sign transfer delete remove";
const CHECKS: &str =
    "show read let see check ask hear look listen tell approve review confirm play run";
const AGREES: &str = "say agree like want tell approve confirm okay ok fine happy ready";
/// "Once I have checked it"
const CHECKED: &str = "say tell approve agree confirm checked read seen looked heard reviewed approved agreed confirmed \
                       told said";
const OKAY: &str = "okay ok approval confirmation permission consent word yes go";
/// Whoever takes something back begins with one of them.
const TURNS: &str = "no wait stop actually sorry oops hold on";
/// They can stand between.
const LITTLE: &str = "please but and then now well oh okay ok so just first also";
const IT: &str = "it this that these them";
/// The last word of "stop at the payment page" and "leave the last step to me".
const PAYING: &str = "payment pay paying checkout summary overview cart basket";
const LAST: &str = "last final end";
pub(super) const DAYS: &str =
    "monday tuesday wednesday thursday friday saturday sunday tomorrow next";
/// What is booked has a time of its own.
const BOOKS: &str = "book reserve rent hire booking reservation appointment";

impl Request {
    /// "Read it to me first", "wait for my okay", "send it when I say so"
    pub(super) fn is_put_off(&self, by: usize, end: usize) -> bool {
        /// "Cut the first ten seconds and show it to me first" is about the video, and they can take it back.
        const MAKES: &str = "cut trim crop shorten say";
        /// "Clean up my mails, but let me see them first" is about none of them.
        const CLEANED: &str = "video clip recording movie film song track audio sound photo picture image text sentence \
                               paragraph document";
        let all = by + 1..self.words.len();
        let mut later = all.clone().filter(|&at| self.is_request(at));
        if later.any(|at| self.is_dont_do_it(at, by) || self.takes_it_back(at)) {
            return true;
        }
        let sentence = self.end(by, Gap::Stop);
        let mut here = (by + 1..sentence).filter(|&at| self.is_request(at));
        let is_letter = self.is_letter(by);
        // "Book a table, but not before Wednesday" says for when it is.
        let books = is_in(BOOKS, self.text(end)) || is_in(BOOKS, self.text(by));
        let is_late = |at| {
            self.is_not_now(at) && !(books && self.names_a_day(at + 2))
                || self.is_not_to_go_out(at)
                || is_letter && self.is_for_nobody(at)
        };
        if here.clone().any(is_late) || self.before(by) == "later" && self.before(by - 1) != "you" {
            return true;
        }
        let is_cleaned = self.text(by) == "clean" && self.has_any(CLEANED);
        if is_cleaned || is_in(MAKES, self.text(by)) {
            return false;
        }
        here.any(|at| self.has_to_wait(at, by, true))
            || self.waits_for_them(end)
            || self.is_put_off_later(by, sentence)
    }

    /// "Tomorrow at nine" in "send it tomorrow at nine", for the last order with one of these verbs. The mail "from Friday" and the
    /// plan "for tomorrow" name no time for it.
    pub(in crate::safety) fn another_time(&self, verbs: &str) -> Option<String> {
        let mut time = None;
        for at in 0..self.words.len() {
            if is_in(verbs, self.bare(at)) && self.is_told(at) == Some(true) {
                time = self.time_at_the_end(at);
            }
        }
        time
    }

    fn time_at_the_end(&self, verb: usize) -> Option<String> {
        const PARTS: &str = "tomorrow tonight morning afternoon evening night noon midnight at on around after before in week month \
                             please first thing am pm oclock an a hour hours minute minutes day days half quarter past to";
        const UNITS: &str = "minute minutes hour hours day days week weeks half quarter";
        let is_number =
            |at: usize| self.words[at].amount.is_some() || one_number(self.text(at)).is_some();
        let end = self.end(verb, Gap::Comma);
        // "Delete the meetings on Friday" says which ones.
        let is_it = is_in(IT, self.after(verb));
        let begins = |at: usize| match (self.text(at), self.after(at)) {
            ("tomorrow", _) => {
                let is_theirs = is_in(
                    "for from of in about until till by since the",
                    self.before(at),
                );
                is_it || !is_theirs && !is_in(SAME_VERBS[0], self.text(verb))
            }
            ("tonight", _) => is_it,
            ("on", day) => is_it && is_in(DAYS, day),
            ("next", when) => is_it && (is_in("week month", when) || is_in(DAYS, when)),
            ("at", "noon" | "midnight") => is_it,
            ("at", _) => is_it && at + 1 < end && is_number(at + 1),
            ("in", _) => is_it && (at + 1..end.min(at + 4)).any(|at| is_in(UNITS, self.text(at))),
            _ => false,
        };
        let is_time =
            |at: usize| is_in(PARTS, self.text(at)) || is_in(DAYS, self.text(at)) || is_number(at);
        let mut all = verb + 1..end;
        let from = all.find(|&at| begins(at) && (at..end).all(is_time) && self.is_request(at))?;
        let words: Vec<_> = (from..end).map(|at| self.text(at)).collect();
        Some(words.join(" "))
    }

    fn is_request(&self, at: usize) -> bool {
        self.words[at].within == Within::Request
    }

    /// The place behind the last word of this part, sentence or line.
    pub(super) fn end(&self, at: usize, gap: Gap) -> usize {
        let last = (at..self.words.len()).find(|&at| self.words[at].gap >= gap);
        last.map_or(self.words.len(), |last| last + 1)
    }

    /// A speech model ends a sentence at every pause: "Reply to Kim. Show it to me first." Then it counts only if it speaks of
    /// nothing else.
    fn is_put_off_later(&self, by: usize, from: usize) -> bool {
        const ONLY: &str = "the my a reply answer message mail email text letter draft drafts to me i im ive id ill want need \
                            have had would like let see read show check hear approve review look at over through wait hold off \
                            on for until till say so tell when before you send goes out first beforehand not yet as in leave \
                            keep save unsent open there ready window screen ask with by run approval confirmation permission \
                            what wrote is";
        let mut from = from;
        let mut is_next = true;
        while from < self.words.len() {
            let end = self.end(from, Gap::Stop);
            let mut sentence = from..end;
            let is_about_it = sentence.clone().all(|at| {
                let lists = [ONLY, IT, TURNS, LITTLE];
                self.is_request(at) && lists.iter().any(|list| is_in(list, self.text(at)))
            });
            // "Open the calendar. Let me see it." is about the calendar.
            let waits = |at| self.is_not_now(at) || self.has_to_wait(at, by, is_next);
            if is_about_it && sentence.any(waits) {
                return true;
            }
            is_next &= is_about_it;
            from = end;
        }
        false
    }

    /// `is_near` if nothing else was spoken of since the order.
    fn has_to_wait(&self, at: usize, by: usize, is_near: bool) -> bool {
        self.is_first(at, by)
            || self.waits_for_an_okay(at)
            || self.says_when(at)
            || is_near && (self.lets_them_see(at) || self.stays_open(at, by))
    }

    /// "But not now", "not yet", "not until Friday", "not before next week"
    fn is_not_now(&self, at: usize) -> bool {
        self.text(at) == "not"
            && match self.after(at) {
                "now" | "yet" => self.after(at + 1).is_empty(),
                "until" | "till" => true,
                "before" => {
                    let who = self.after(at + 1);
                    let mut rest = at + 2..self.end(at, Gap::Comma);
                    // "Not before you have checked the sum" is for openctrl.
                    let mut asks_me = || rest.any(|at| self.text(at) == "me");
                    is_in(DAYS, who) || is_in("i ive im my", who) || who == "you" && asks_me()
                }
                _ => false,
            }
    }

    /// "Friday" and "the 12th", as the word at this place
    fn names_a_day(&self, at: usize) -> bool {
        let at = at + usize::from(self.words.get(at).is_some_and(|word| word.text == "the"));
        let day = self.words.get(at).map_or("", |word| &*word.text);
        is_in(DAYS, day) || day.starts_with(|first: char| first.is_ascii_digit())
    }

    /// "It must not go out yet", but not "it must not go out of date"
    fn is_not_to_go_out(&self, at: usize) -> bool {
        self.text(at) == "go"
            && self.after(at) == "out"
            && matches!(
                self.after(at + 1),
                "" | "yet" | "now" | "today" | "before" | "until"
            )
            && self.forbidding(at).is_some()
    }

    /// "Nobody should get it yet"
    fn is_for_nobody(&self, at: usize) -> bool {
        let who = at + usize::from(self.text(at) == "no" && self.after(at) == "one");
        let is_nobody = self.text(at) == "nobody" || who > at;
        is_nobody
            && is_in(MODALS, self.after(who))
            && is_in("get see receive read have", self.after(who + 1))
            && is_in(IT, self.after(who + 2))
            && is_in("yet now before until", self.after(who + 3))
    }

    /// "Send Kim a message that I have to check it first" says what the message says.
    fn is_said(&self, at: usize, part: usize, ends: &str) -> bool {
        const LETTERS: &str = "message mail email text note letter";
        let before = (part..at).rev();
        let mut before = before.take_while(|&at| !is_in(ends, self.text(at)));
        before.any(|at| self.text(at) == "that" && is_in(LETTERS, self.before(at)))
    }

    /// "Send it to Sam. No, don't do it"
    fn is_dont_do_it(&self, at: usize, by: usize) -> bool {
        /// Whoever speaks makes no pause before it: "a message that I am late no don't do it".
        const TURNS: &str = "and but then no stop wait sorry actually";
        let part = self.start(at, Gap::Comma).max(by);
        // "Book it. If they want a deposit, don't do it"
        let sentence = self.start(at, Gap::Stop);
        let depends = sentence > by && is_in("if unless", self.text(sentence));
        is_in("dont never", self.text(at))
            && self.after(at) == "do"
            && is_in("it that this", self.after(at + 1))
            && matches!(self.after(at + 2), "" | "now" | "yet" | "today" | "please")
            && !depends
            && !self.is_said(at, part, TURNS)
    }

    /// "Actually, don't", "no wait, don't", "better not", "I changed my mind", and "wait" at the very end.
    fn takes_it_back(&self, at: usize) -> bool {
        let is_last = matches!(self.after(at), "" | "please" | "yet" | "now");
        let from = match (self.before(at), self.text(at)) {
            (_, "dont") if is_last => at,
            ("better", "not") if is_last => at - 1,
            // "I'd rather not", "I would rather not"
            ("rather", "not") if is_last => match self.before(at - 1) {
                "id" => at - 2,
                "would" if self.before(at - 2) == "i" => at - 3,
                _ => at - 1,
            },
            ("my", "mind") if is_last && self.before(at - 1) == "changed" => {
                match self.before(at - 2) {
                    "i" | "ive" => at - 3,
                    _ => at - 2,
                }
            }
            ("never", "mind") | ("forget", "it" | "that") if is_last => at - 1,
            (_, "nevermind") if is_last => at,
            ("hold", "on") if at + 1 == self.words.len() => at - 1,
            (_, "wait" | "stop") if at + 1 == self.words.len() => at,
            _ => return false,
        };
        let is_wait = is_in("wait stop on", self.text(at));
        let mut first = from;
        let mut turns = false;
        while !self.before(first).is_empty() && self.is_turn(first - 1) {
            turns |= is_in(TURNS, self.before(first));
            // "Write to Sam and wait" takes nothing back.
            if is_wait && is_in("and then", self.before(first)) {
                return false;
            }
            first -= 1;
        }
        // "If he is on holiday, don't"
        let sentence = self.start(at, Gap::Stop);
        let depends = (sentence..first).any(|at| is_in("if unless when whenever", self.text(at)));
        turns || !depends && (first < from || self.before(first).is_empty())
    }

    /// "Show it to me first", "but first let me read it", and not "don't ask me first"
    fn is_first(&self, at: usize, by: usize) -> bool {
        let part = self.start(at, Gap::Comma).max(by);
        let is_check = |at: &usize| is_in(CHECKS, self.text(*at));
        let is_wanted =
            |checks: Option<usize>| checks.is_some_and(|at| self.forbidding(at).is_none());
        let has_me =
            |mut places: std::ops::Range<usize>| places.any(|at| is_in("me i", self.text(at)));
        if self.text(at) == "first" && self.begins(at) != super::Begins::No {
            let end = self.end(at, Gap::Comma);
            return is_check(&(at + 1)) && has_me(at + 1..end);
        }
        is_in("first beforehand", self.text(at))
            && !self.is_said(at, part, "and but then")
            && (self.after(at).is_empty() || is_in("and then before so please", self.after(at)))
            && !is_in("the my at your", self.before(at))
            && has_me(part..at)
            && is_wanted((part..at).find(is_check))
    }

    /// "Wait for my okay", "hold it until I have read it"
    fn waits_for_an_okay(&self, at: usize) -> bool {
        const HAS_TO: &str = "have need must should can could to please first do be sure make";
        let mut from = at;
        while is_in(HAS_TO, self.before(from)) {
            from -= 1;
        }
        // Not in "a message that she should wait for me", and Kim is to read "write to Kim you have to wait".
        let is_you = || {
            let you = from.saturating_sub(1);
            let is_new = || self.begins(you) != super::Begins::No;
            self.before(from) == "you" && (is_new() || is_in("want like need", self.before(you)))
        };
        let is_told = self.begins(from) != super::Begins::No || is_you();
        let mut what = at;
        while is_in("it off on this that", self.after(what)) {
            what += 1;
        }
        is_in("wait hold", self.text(at))
            && is_told
            && !is_in(FORBIDS, self.before(at))
            && !is_in(FORBIDS, self.before(from))
            && match self.after(what) {
                "for" => is_in("me my", self.after(what + 1)),
                "until" | "till" => is_in("i ive im", self.after(what + 1)),
                _ => false,
            }
    }

    /// "Let me check it", "let me have a look at the reply"
    fn lets_them_see(&self, at: usize) -> bool {
        const SEES: &str = "see read check hear review approve look have";
        const WHAT: &str = "it this that these them a the your look at over through please reply answer letter mail email \
                            message text draft";
        let mut last = at + 2;
        while is_in(WHAT, self.after(last)) {
            last += 1;
        }
        self.text(at) == "let"
            && self.after(at) == "me"
            && is_in(SEES, self.after(at + 1))
            && (self.after(last).is_empty() || is_in("first before and but", self.after(last)))
    }

    /// "Until I say so", "ask me before it goes out"
    fn says_when(&self, at: usize) -> bool {
        match self.text(at) {
            "until" | "till" => {
                self.after(at) == "i"
                    && is_in(AGREES, self.after(at + 1))
                    && self.after(at + 2) != "stop"
            }
            "before" => {
                self.before(at) == "me"
                    && is_in("it this that", self.after(at))
                    && is_in("goes leaves gets is", self.after(at + 1))
            }
            _ => false,
        }
    }

    /// "Leave it open", "keep it in the window"
    fn stays_open(&self, at: usize, by: usize) -> bool {
        let place = (self.after(at + 1), self.after(at + 2), self.after(at + 3));
        self.is_letter(by)
            && is_in("leave keep", self.text(at))
            && self.begins(at) != super::Begins::No
            && is_in("it this that", self.after(at))
            && (is_in("open unsent there ready", place.0)
                || matches!(place, ("in", "the", "window") | ("on", "the", "screen")))
    }

    fn is_letter(&self, at: usize) -> bool {
        let mut letters = SAME_VERBS[1].split_whitespace();
        letters.any(|verb| self.is_verb(at, verb))
    }

    /// "Send the report to Kim once I have checked it", "only after my approval", "send it later". `end` is the place of the
    /// order. "Message Sam I'll call when I'm done" and "send it and remind me when I have read it" are about something else.
    fn waits_for_them(&self, end: usize) -> bool {
        const NEAR: usize = 4;
        const DOES: &str = "call ring wake come go give make book order pay buy put set play turn";
        let is_sent = is_in(THINGS_SENT, self.text(end));
        if !is_sent && !self.is_letter(end) {
            return false;
        }
        for at in end + 1..self.end(end, Gap::Stop) {
            let word = self.text(at);
            let is_new =
                is_in("and then or", self.before(at)) || self.words[at - 1].gap > Gap::None;
            let is_other = is_new
                && [HANDLES, TELLS, WRITES, PRESSES, DOES]
                    .iter()
                    .any(|list| is_in(list, word))
                && !self.is_a_thing(at);
            if matches!(self.words[at].within, Within::Message | Within::Quote)
                || is_other
                || is_in(SUBJECTS, word)
                || is_in("that which me us", word)
                    && !is_in("to for", self.before(at))
                    && at > end + 1
            {
                return false;
            }
            let waits = match word {
                "when" | "once" | "after" | "if" if is_in("i ive im id", self.after(at)) => {
                    let is_near = is_sent && at <= end + NEAR && self.is_together(end, at);
                    let said = at + 2..self.end(at, Gap::Comma);
                    let mut said = said.take(NEAR).map(|at| self.text(at));
                    match word {
                        // "If I have enough credit" is something to look up.
                        "if" => said.any(|word| is_in(AGREES, word)),
                        _ => is_near || said.any(|word| is_in(CHECKED, word)),
                    }
                }
                "after" | "on" | "upon" => {
                    self.after(at) == "my" && is_in(OKAY, self.after(at + 1))
                }
                // "Order a pizza for later" says for when it is.
                "later" => {
                    matches!(self.after(at), "" | "today" | "tonight")
                        && !self.is_another_later(end, at)
                }
                _ => false,
            };
            if waits {
                return true;
            }
        }
        false
    }

    /// "Reply to Kim see you later", "book the table an hour later" and "order a pizza for later" are not about when it is done.
    /// `end` is the place of the order.
    fn is_another_later(&self, end: usize, at: usize) -> bool {
        const MEETS: &str = "you see talk speak lets maybe";
        const TIME: &str = "hour hours minute minutes day days week weeks month months year years";
        let is_only_written = !is_in(THINGS_SENT, self.text(end));
        // "Mail Kim the report, maybe later" is no text for Kim.
        let is_aside = |at: usize| self.text(at) == "maybe" && self.words[at - 1].gap > Gap::None;
        let says_it = || (end + 1..at).any(|at| is_in(MEETS, self.text(at)) && !is_aside(at));
        let is_when = is_in(TIME, self.before(at)) || !self.after(at).is_empty();
        self.before(at) == "for"
            || is_only_written && says_it()
            || is_in(BOOKS, self.text(end)) && is_when
    }

    /// "Before you send it" and "until I say send". It has to wait if the person wants to see or say something first, and it is not
    /// for openctrl behind "stop".
    pub(super) fn waits(&self, at: usize) -> Option<bool> {
        const WHO: &str =
            "you we i they it can could may say tell really actually even ever finally";
        const STOPS: &str = "stop pause halt end finish";
        let mut before = at;
        for _ in 0..5 {
            match self.before(before) {
                "until" | "till" => return Some(true),
                "before" => {
                    let mut stop = before - 1;
                    while is_in("right just short shortly there", self.before(stop)) {
                        stop -= 1;
                    }
                    if is_in(STOPS, self.before(stop)) {
                        return Some(self.forbidding(stop - 1).is_none());
                    }
                    let start = self.start(before, Gap::Stop);
                    // "Don't ask me before you send it"
                    let is_no =
                        |at: usize| is_in(CHECKS, self.text(at)) && self.forbidding(at).is_some();
                    let part = self.start(before, Gap::Comma);
                    let from = match (part..before).any(is_no) {
                        true => before,
                        false => start,
                    };
                    let mut said = (from..before).map(|at| self.text(at));
                    let sees = said.any(|word| is_in("me i us we my ill wait", word));
                    return Some(sees || self.text(before) == "i");
                }
                word if is_in(WHO, word) => before -= 1,
                _ => return None,
            }
        }
        None
    }

    /// "I will send it myself", "I'd like to pay it myself", "I'll pay"
    pub(super) fn is_done_by_them(&self, at: usize, costs: bool) -> bool {
        let verb = at;
        let mut at = at;
        while is_in(super::ADVERBS, self.before(at)) {
            at -= 1;
        }
        let will = |word: &str| is_in("will can could shall", word);
        let before = self.before(at);
        let theirs = before == "ill"
            || (will(before) && self.before(at - 1) == "i")
            || (before == "me" && self.before(at - 1) == "let");
        // "But let me pay with my card"
        let is_but = before == "me" && theirs && self.before(at - 2) == "but";
        // "I will pay by card" only says how.
        let mut what = verb;
        while is_in(IT, self.after(what)) {
            what += 1;
        }
        let is_all = matches!(self.after(what), "" | "later" | "then");
        let needs_more = costs || self.is_verb(verb, "pay");
        self.is_myself(verb) || theirs && (!needs_more || is_all || is_but)
    }

    /// "I want to send it myself", but neither "I want to send it to myself" nor "I want to mail myself the list".
    fn is_myself(&self, at: usize) -> bool {
        let part = self.start(at, Gap::Comma)..self.end(at, Gap::Comma);
        let last = part.end - 1;
        // "On my own"
        let is_alone =
            self.text(last) == "own" && self.before(last) == "my" && self.before(last - 1) == "on";
        let is_mine = |at: usize| is_in("i id ill im ive me", self.text(at));
        let is_letter = self.is_letter(at) && !self.text(at).ends_with("ing");
        (self.text(last) == "myself" || is_alone)
            && last > at
            && !is_in("to for of about with", self.before(last))
            && (last > at + 1 || !is_letter)
            && (part.start..at).any(is_mine)
            && !(at + 1..last).any(|at| is_in(SUBJECTS, self.text(at)))
    }

    /// "Leave the payment to me", "stop at the last page", "go only as far as the checkout", "I'll do the sending": which of these
    /// verbs it keeps from being done. `at` is the place where such words begin. `is_ordered` if one of them was ordered before:
    /// "send it and leave the rest to me".
    pub(super) fn ends_before<'a>(
        &self,
        at: usize,
        on_buttons: &'a str,
        is_ordered: bool,
    ) -> Option<&'a str> {
        const FAR: usize = 6;
        const STOPS: &str = "stop pause halt end wait";
        if !self.is_request(at) || self.forbidding(at).is_some() {
            return None;
        }
        let verbs = || on_buttons.split_whitespace();
        // "Clean up the folder and stop there" is about the whole of it.
        let the_rest = || {
            let is_last = !is_ordered && verbs().any(|verb| is_in("send pay buy", verb));
            verbs().next().filter(|_| is_last)
        };
        let stops = is_in(STOPS, self.text(at));
        let next = (self.text(at), self.after(at), self.after(at + 1));
        let from = match next {
            (_, "there", "") if stops => return the_rest(),
            (_, "at" | "before" | "with", _) if stops => at + 1,
            (_, "right" | "just" | "shortly", "at" | "before") if stops => at + 2,
            ("only", "up", "to") | ("as", "far", "as") | ("no" | "not", "further", "than") => {
                at + 2
            }
            ("leave", ..) if self.is_left_to_me(at) => at,
            _ => self.does_it(at)?,
        };
        let end = self.end(at, Gap::Comma);
        let named = |at: usize| match self.text(at) {
            word if is_in(PAYING, word) => verbs().find(|verb| *verb == "pay"),
            word if is_in(LAST, word) && (stops || self.is_last_step(at)) => verbs().next(),
            "rest" => the_rest(),
            _ => verbs().find(|verb| self.is_verb(at, verb)),
        };
        let behind = from + 1..end.min(from + FAR);
        let mut behind = behind.take_while(|&at| !is_in("and but then", self.text(at)));
        // "The payment I will do myself"
        let is_before = is_in("ill i", next.0) && matches!(self.after(from), "" | "myself");
        let mut before = (self.start(at, Gap::Comma)..at).filter(|_| is_before);
        let is_bare = next.0 == "leave" && next.1 != "the" && self.is_last_of(at, "me");
        match behind.find_map(named).or_else(|| before.find_map(named)) {
            None if is_bare => the_rest(),
            verb => verb,
        }
    }

    /// "The last step", and not "the last one" of the slides
    fn is_last_step(&self, at: usize) -> bool {
        matches!(
            self.after(at),
            "" | "step" | "page" | "click" | "part" | "bit" | "button" | "to" | "myself"
        )
    }

    /// "Leave the sending to me", "leave it to me to send it"
    fn is_left_to_me(&self, at: usize) -> bool {
        let mut rest = at + 1..self.end(at, Gap::Comma);
        is_in("the that it this", self.after(at))
            && rest.any(|at| {
                self.text(at) == "to"
                    && self.after(at) == "me"
                    && is_in("to and", self.after(at + 1)) | self.after(at + 1).is_empty()
            })
    }

    fn is_last_of(&self, at: usize, word: &str) -> bool {
        self.text(self.end(at, Gap::Comma) - 1) == word
    }

    /// The last word of "I'll do", "let me take care of", "I want to make".
    fn does_it(&self, at: usize) -> Option<usize> {
        const WANTS: &str = "will can want would like to ll shall";
        let start = at;
        let is_wish = self.text(at) == "id" || is_in("want would", self.after(at));
        let mut at = match (self.text(at), self.after(at)) {
            ("ill" | "id", _) => at,
            ("i", "will" | "can" | "want" | "would") | ("let", "me") => at + 1,
            _ => return None,
        };
        while is_in(WANTS, self.after(at)) {
            at += 1;
        }
        let does = match (self.after(at), self.after(at + 1), self.after(at + 2)) {
            ("do" | "make" | "handle" | "manage" | "finish", ..) => at + 1,
            ("take", "care", "of") => at + 3,
            ("see", "to", _) | ("deal", "with", _) => at + 2,
            _ => return None,
        };
        // "I want to make a payment" is an order. "Book the ticket, I want to make the payment" is none to pay.
        let is_theirs = || {
            let is_order = |at: usize| !is_in(super::BEFORE_AN_ORDER, self.text(at));
            self.after(does) == "the" && (0..start).any(is_order)
        };
        (!is_wish || self.is_last_of(start, "myself") || is_theirs()).then_some(does)
    }

    /// Whether it says anywhere to end before this, which was ordered.
    pub(super) fn stops_short_of(&self, verb: &str) -> bool {
        (0..self.words.len()).any(|at| self.ends_before(at, verb, true).is_some())
    }

    /// "Tell Mom I'm late, but read it to me first": what Mom hears ends before the "but".
    pub(super) fn end_messages(&mut self) {
        for at in 1..self.words.len() {
            if !self.is_for_openctrl_again(at) {
                continue;
            }
            for word in &mut self.words[at..] {
                if word.within == Within::Message {
                    word.within = Within::Request;
                }
                if word.gap >= Gap::Stop {
                    break;
                }
            }
            // "... but read it to me first and ask Sam to pay it"
            let next = (at + 1..self.end(at, Gap::Stop)).find(|&at| self.tells_somebody(at));
            if let Some(next) = next {
                self.mark(next + 2, Gap::Stop, Within::Message);
            }
        }
    }

    fn is_for_openctrl_again(&self, at: usize) -> bool {
        let is_message = |at: &usize| self.words[*at].within == Within::Message;
        let message = (0..at)
            .rev()
            .take_while(|at| is_message(at) && self.words[*at].gap < Gap::Stop);
        let Some(message) = message.last().filter(|_| is_message(&at)) else {
            return false;
        };
        let is_but = self.before(at) == "but";
        let is_pause = self.words[at - 1].gap == Gap::Comma;
        let is_and = self.before(at) == "and";
        // "Ask Kim to write the text and show it to me first" is all for Kim.
        if !(is_but || is_pause || is_and && !self.is_an_errand(message, at)) {
            return false;
        }
        let end = self.end(at, Gap::Comma);
        let mut from = at;
        while from + 1 < end && is_in(LITTLE, self.text(from)) {
            from += 1;
        }
        let rest = |list: &str| (from + 1..end).any(|at| is_in(list, self.text(at)));
        let it = is_in(IT, self.after(from));
        match self.text(from) {
            "show" | "read" | "play" | "run" | "check" => rest("me"),
            // "And ask her to pay it for me" is one more message.
            "ask" => self.after(from) == "me",
            "let" => self.after(from) == "me" && is_in(CHECKS, self.after(from + 1)),
            "not" => !is_and && self.is_not_now(from) && is_in("now yet", self.after(from)),
            "leave" | "keep" => {
                it && (rest("draft drafts unsent") || !is_and && rest("open there ready window"))
            }
            "save" | "put" => it && rest("draft drafts"),
            // "Please wait until I'm there" is for the driver.
            "wait" | "hold" => {
                let sees = || rest(CHECKED) || rest(AGREES);
                rest("until till") && rest("i ive im") && sees() || rest("my") && rest(OKAY)
            }
            "i" | "ill" | "id" => {
                is_but && self.text(end - 1) == "myself" && is_in(IT, self.before(end - 1))
            }
            // "I'm late, no wait, don't", and not "tell Sam no, don't"
            _ => {
                let says_more = (message..at).any(|at| !self.is_turn(at));
                is_pause && says_more && self.is_taken_back(from)
            }
        }
    }

    /// Whether nothing else stands there up to the end of the sentence: "no wait, don't"
    fn is_taken_back(&self, from: usize) -> bool {
        let last = self.end(from, Gap::Stop) - 1;
        self.takes_it_back(last)
            && is_in("dont not", self.text(last))
            && (from..last).all(|at| self.is_turn(at) || self.text(at) == "better")
    }

    fn is_turn(&self, at: usize) -> bool {
        is_in(TURNS, self.text(at)) || is_in(LITTLE, self.text(at))
    }

    /// "To come over", "my brother to come", "he should come", "you have to come": somebody else is to do something.
    fn is_an_errand(&self, message: usize, end: usize) -> bool {
        let has_to = |at: usize| {
            let must = match self.text(at) {
                "has" | "have" | "needs" | "need" => self.after(at) == "to",
                word => is_in("should must", word),
            };
            must && is_in("he she they you", self.before(at))
        };
        self.text(message) == "to"
            || self.after(message) == "to" && !is_in(SUBJECTS, self.text(message))
            || (message..end).any(has_to)
    }
}

/// What people say of something that was done, and of what must not be: "it must not be sent".
const DONE: &[(&str, &str)] = &[
    ("sent", "send"),
    ("submitted", "submit"),
    ("posted", "post"),
    ("published", "publish"),
    ("shared", "share"),
    ("forwarded", "forward"),
    ("answered", "answer"),
    ("paid", "pay"),
    ("bought", "buy"),
    ("ordered", "order"),
    ("booked", "book"),
    ("deleted", "delete"),
    ("removed", "remove"),
    ("erased", "erase"),
    ("cleared", "clear"),
    ("emptied", "empty"),
    ("uninstalled", "uninstall"),
    ("replaced", "replace"),
    ("cancelled", "cancel"),
    ("canceled", "cancel"),
];

impl Request {
    /// "Send" for "sent" in "it must not be sent", and the word itself everywhere else.
    pub(super) fn bare(&self, at: usize) -> &str {
        let word = self.text(at);
        let done = DONE.iter().find(|(done, _)| *done == word);
        match done {
            Some((_, verb)) if self.forbids_passive(at).is_some() || self.has_to_be_done(at) => {
                verb
            }
            _ => word,
        }
    }

    /// "This needs to be sent to Kim", "I want this sent to Kim". Not "the bills that have to be paid" and "I have this paid".
    fn has_to_be_done(&self, at: usize) -> bool {
        const LONGEST: usize = 6;
        // "Sent by Kim", but "sent by Friday"
        let is_by_somebody = self.after(at) == "by" && !is_in(DAYS, self.after(at + 1));
        let asks = is_in("when why how who where", self.after(at));
        if self.words[at].within != Within::Request || is_by_somebody || asks {
            return false;
        }
        if self.before(at) == "be" {
            let is_needed = at > 3
                && self.before(at - 1) == "to"
                && is_in("needs need has have", self.before(at - 2));
            if !is_needed {
                return false;
            }
            let needs = at - 3;
            let mut start = self.start(at, Gap::Comma);
            while start < needs && is_in(BEFORE_AN_ORDER, self.text(start)) {
                start += 1;
            }
            let who = self.text(start);
            let is_it = is_in("it this that these those they", who) && start + 1 == needs;
            let is_thing = is_in("the this that these those my our", who) && start + 1 < needs;
            let mut between = start + 1..needs;
            let is_plain = !between.any(|it| {
                is_in("that which who what does do did", self.text(it))
                    || is_in(FORBIDS, self.text(it))
            });
            return needs - start < LONGEST && (is_it || is_thing && is_plain);
        }
        if at < 2 || !is_in("it this that these them", self.before(at)) {
            return false;
        }
        let verb = at - 2;
        let begins = |at: usize| self.begins(at) != Begins::No;
        match (self.before(verb), self.text(verb)) {
            ("i" | "we", "want" | "need") | ("id", "like") => begins(verb - 1),
            ("would", "like") => verb > 1 && self.before(verb - 1) == "i" && begins(verb - 2),
            (_, "get") => begins(verb),
            _ => false,
        }
    }

    /// The place of the no in "it must not be sent" and "nothing should be deleted".
    pub(super) fn forbids_passive(&self, at: usize) -> Option<usize> {
        const BETWEEN: &str = "be ever yet already now to allowed supposed of them these those";
        if self.before(at) != "be" {
            return None;
        }
        let mut before = (self.start(at, Gap::Comma)..at).rev();
        let is_no = |word: &str| is_in(FORBIDS, word) || is_in("nothing none", word);
        let no = before.find(|&at| {
            let word = self.text(at);
            is_no(word) || !(is_in(BETWEEN, word) || is_in(MODALS, word))
        })?;
        is_no(self.text(no)).then_some(no)
    }

    /// "Contracts" in "the contracts must not be deleted". Empty if it is about all of it: "it", "the mail", "nothing".
    pub(super) fn is_kept_passive(&self, at: usize) -> Vec<&str> {
        let Some(no) = self.forbids_passive(at) else {
            return Vec::new();
        };
        let subject = self.start(at, Gap::Comma)..no;
        let subject = subject.map(|at| self.text(at));
        let is_little = |word: &str| {
            let lists = [
                POINTS,
                OBJECTS,
                IT,
                LITTLE,
                DESCRIBES,
                SUBJECTS,
                super::NAMES_NOTHING,
                "reply answer letter draft",
            ];
            lists.iter().any(|list| is_in(list, word))
        };
        subject.filter(|word| !is_little(word)).collect()
    }
}
