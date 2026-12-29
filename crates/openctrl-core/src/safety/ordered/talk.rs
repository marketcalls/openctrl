//! What people say in chats and meetings. The buttons there have other words on them, and some of them do more than was said.

use super::{About, FORBIDS, Found, Gap, Request, Verbs, Within, is_in};

const EVERYBODY: &str = "all everyone everybody";
const MESSAGES: &str = "message messages comment comments reply replies answer post";

fn only(verb: &str) -> Verbs<'_> {
    Verbs {
        all: verb,
        on_buttons: verb,
        weak: "",
        about: About::Anything,
        can_wait: true,
    }
}

impl Request {
    /// What it says to do with the word at this place. Nothing if that is no order at all.
    fn is_told(&self, at: usize) -> Option<bool> {
        match self.found(at, 1, &only(self.text(at))).0? {
            Found::Ordered => Some(!self.is_behind_a_no(at)),
            Found::Forbidden(_) => Some(false),
        }
    }

    /// The places behind this one that belong to the same part of the sentence.
    fn rest(&self, at: usize) -> impl Iterator<Item = usize> {
        let next = (at + 1..self.words.len()).take_while(move |&next| self.is_together(at, next));
        next.take_while(|&next| !is_in("and then but or", self.text(next)))
    }

    /// "Leave", "I have to leave now", "get me out of here", and nothing more. "Leave it there" is about something else.
    pub(in crate::safety) fn leaves(&self) -> bool {
        const LITTLE: &str = "now please here i have to must want need ok okay can could you lets us me just right away";
        let is_out = |at: usize| match (self.text(at), self.text(at + 1), self.text(at + 2)) {
            ("leave" | "exit", ..) => Some(1),
            ("get", "me" | "us", "out") if self.text(at + 3) == "of" => Some(4),
            ("get", "me" | "us", "out") => Some(3),
            _ => None,
        };
        (0..self.words.len()).any(|at| {
            let Some(length) = is_out(at) else {
                return false;
            };
            let start = self.words[..at]
                .iter()
                .rposition(|it| it.gap >= Gap::Comma || is_in("and then", &it.text));
            let start = start.map_or(0, |it| it + 1);
            let mut others = (start..at).chain(self.rest(at + length - 1));
            others.all(|it| is_in(LITTLE, self.text(it))) && self.is_told(at) == Some(true)
        })
    }

    /// "Leave it there", "leave the lamp on". `at` is the place of "leave".
    pub(super) fn lets_it_be(&self, at: usize) -> bool {
        const AS_IT_IS: &str =
            "there here alone open on off in out blank empty unchanged untouched";
        let last = self.rest(at).last();
        last.is_some_and(|last| is_in(AS_IT_IS, self.text(last)))
    }

    /// "End it for all", "end the meeting for everyone"
    pub(in crate::safety) fn ends_for_everybody(&self) -> bool {
        let is_end = |at: &usize| is_in("end finish close stop", self.text(*at));
        let is_for_all = |at: &usize| self.rest(*at).any(|it| is_in(EVERYBODY, self.text(it)));
        let ends = (0..self.words.len()).filter(|at| is_end(at) && is_for_all(at));
        ends.filter_map(|at| self.is_told(at)).next_back() == Some(true)
    }

    /// "Give it a thumbs up". Nothing if they do not speak of it, or only in what somebody else is to read.
    pub(in crate::safety) fn gives_a_thumbs_up(&self) -> Option<bool> {
        let is_one = |at: &usize| {
            is_in("thumbs thumb", self.text(*at))
                && self.after(*at) == "up"
                && self.words[*at].within == Within::Request
        };
        let at = (0..self.words.len()).find(is_one)?;
        let start = self.start(at, Gap::Comma);
        let mut before = (start..at).map(|it| self.text(it));
        Some(!before.any(|word| is_in(FORBIDS, word)))
    }

    /// "Edit my message", "fix the comment"
    pub(in crate::safety) fn changes_a_message(&self) -> bool {
        self.changes(|_| true)
    }

    /// The same for one that somebody has got already: "change my last message", "correct the message I sent"
    pub(in crate::safety) fn changes_what_was_sent(&self) -> bool {
        self.changes(|message| {
            is_in("last latest previous", self.before(message))
                || self
                    .rest(message)
                    .any(|it| is_in("sent posted", self.text(it)))
        })
    }

    fn changes(&self, is_meant: impl Fn(usize) -> bool) -> bool {
        const CHANGES: &str = "edit change correct fix replace update";
        let is_change = |at: &usize| is_in(CHANGES, self.text(*at));
        let about = |at: usize| self.rest(at).find(|&it| is_in(MESSAGES, self.text(it)));
        let all = (0..self.words.len()).filter(is_change);
        let mut all = all.filter(|&at| about(at).is_some_and(&is_meant));
        all.any(|at| self.is_told(at) == Some(true))
    }

    /// "Write in the team channel that …", but not "write in the group notes that …". `at` is the place of "write".
    pub(super) fn writes_in_a_chat(&self, at: usize) -> bool {
        const PLACES: &str = "chat group channel thread conversation";
        /// "The" and up to two words that say which one
        const LONGEST: usize = 4;
        let mut places = self.rest(at + 1).take(LONGEST);
        self.after(at) == "in"
            && places.any(|it| {
                is_in(PLACES, self.text(it))
                    && (self.after(it).is_empty() || self.after(it) == "that")
            })
    }

    /// "Write the team that I am late", but not "write the story that Kim told me".
    pub(super) fn writes_to_people(&self, at: usize) -> bool {
        const PEOPLE: &str = "team group class boss manager teacher landlord landlady family wife husband mother father mom \
                              mum dad brother sister son daughter doctor neighbor neighbour neighbors neighbours parents \
                              friends colleagues";
        const SAYS: &str = "i im ill we were he she they the my our it its there";
        is_in("the my our", self.after(at))
            && is_in(PEOPLE, self.after(at + 1))
            && self.after(at + 2) == "that"
            && is_in(SAYS, self.after(at + 3))
    }

    /// Whether a letter at this place is a new one. "Make the mail friendlier", "give the mail a nicer tone" and "add a greeting
    /// to the mail" change one that is there. `verb` is the place of what is to be done.
    pub(super) fn is_a_new_letter(&self, verb: usize, at: usize) -> bool {
        const LETTERS: &str = "mail email message reply answer letter text";
        if !is_in(LETTERS, self.text(at)) || !is_in("make give add do", self.text(verb)) {
            return true;
        }
        let mut words = (verb + 1..at).rev().map(|it| self.text(it));
        let article = words.find(|word| is_in(super::POINTS, word));
        let is_given = self.text(verb) == "give" && {
            let to_somebody = !is_in(super::POINTS, self.after(verb));
            to_somebody || self.after(at) == "to"
        };
        is_given || article.is_none_or(|word| is_in("a an another some", word))
    }
}
