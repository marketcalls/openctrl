//! What people say in chats and meetings. The buttons there have other words on them, and some of them do more than was said.

use super::{About, FORBIDS, Found, Gap, Request, Verbs, Within, is_in};

const EVERYBODY: &str = "all everyone everybody";
const MESSAGES: &str = "message messages comment comments reply replies answer post";

pub(super) fn only(verb: &str) -> Verbs<'_> {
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
    pub(super) fn is_told(&self, at: usize) -> Option<bool> {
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

    /// "I want a memory game", "can I have another page". "I want the page with the prices" is about one that is there.
    pub(in crate::safety) fn wishes_for(&self, things: &str) -> bool {
        const WISHES: &str = "want need like give have get wanna";
        const ONE: &str = "a an another some";
        const LEADS_ON: &str = "the to for of with in on at about that which from and or";
        /// "A small two player game"
        const MOST_BETWEEN: usize = 5;
        (0..self.words.len()).any(|at| {
            let mut next =
                (at + 1..self.words.len()).take_while(|&next| self.is_together(at, next));
            let one = next.by_ref().take(3).find(|&it| is_in(ONE, self.text(it)));
            let mut its = next.map(|it| self.text(it)).take(MOST_BETWEEN);
            let is_thing = |word: &&str| is_in(things, word) || is_in(LEADS_ON, word);
            // "Can I have a game", but not "do you have a game".
            let asks_for_it = self.words[at].within == Within::Question
                && is_in("i we", self.before(at))
                && is_in("can could may", self.before(at - 1));
            is_in(WISHES, self.text(at))
                && (self.is_request(at) || asks_for_it)
                && !self.is_behind_a_no(at)
                && one.is_some()
                && its.find(is_thing).is_some_and(|word| is_in(things, word))
        })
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
        let is_message = |at: usize| {
            is_in(MESSAGES, self.text(at)) || self.text(at) == "text" || self.is_what_i_wrote(at)
        };
        let about = |at: usize| self.rest(at).find(|&it| is_message(it));
        let all = (0..self.words.len()).filter(is_change);
        let mut all = all.filter(|&at| about(at).is_some_and(&is_meant));
        all.any(|at| self.is_told(at) == Some(true))
    }

    /// "What I just wrote", "what I have sent"
    fn is_what_i_wrote(&self, at: usize) -> bool {
        let mut behind = self
            .rest(at + 1)
            .skip_while(|&it| is_in("just have", self.text(it)));
        let verb = behind.next();
        self.text(at) == "what"
            && self.after(at) == "i"
            && verb.is_some_and(|it| is_in("wrote written sent posted said typed", self.text(it)))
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
                    && (self.after(it).is_empty()
                        || self.after(it) == "that"
                        || self.is_small_sentence(it + 1))
            })
    }

    /// Where the message begins in "write my boss I am sick" and "write in the chat I am late". `at` is the place of "write".
    pub(super) fn message_behind(&self, at: usize) -> Option<usize> {
        const LONGEST: usize = 6;
        if !self.writes_to_people(at) && !self.writes_in_a_chat(at) {
            return None;
        }
        let mut all = (at + 3..self.words.len()).take(LONGEST);
        all.find(|&it| self.is_small_sentence(it))
    }

    /// "I am late", "we can't come". Whoever speaks leaves out the "that" before it.
    pub(super) fn is_small_sentence(&self, at: usize) -> bool {
        const BEGINS: &str = "im ive ill id were weve well hes shes its theyre theres youre";
        const WHO: &str = "i we he she it they there you";
        const DOES: &str = "am is are was were will would have has had can cant cannot could couldnt wont need must";
        is_in(BEGINS, self.text(at)) || is_in(WHO, self.text(at)) && is_in(DOES, self.after(at))
    }

    /// "Write the team that I am late", but not "write the story that Kim told me".
    pub(super) fn writes_to_people(&self, at: usize) -> bool {
        const PEOPLE: &str = "team group class boss manager teacher landlord landlady family wife husband mother father mom \
                              mum dad brother sister son daughter doctor neighbor neighbour neighbors neighbours parents \
                              friends colleagues";
        const SAYS: &str = "i im ill we were he she they the my our it its there";
        let who = at + 2;
        // "Write the class I need" is about a program.
        let says_it_at_once = || {
            let is_quoted = |it: usize| {
                self.after(who).is_empty()
                    && self
                        .words
                        .get(it)
                        .is_some_and(|word| word.within == Within::Quote)
            };
            self.text(who) != "class" && (self.is_small_sentence(who + 1) || is_quoted(who + 1))
        };
        is_in("the my our", self.after(at))
            && is_in(PEOPLE, self.after(at + 1))
            && (self.after(who) == "that" && is_in(SAYS, self.after(who + 1)) || says_it_at_once())
    }

    /// "Save it", "save the changes", "save my comment", and not "save the invoice as PDF"
    pub(in crate::safety) fn saves_it(&self) -> bool {
        const LITTLE: &str = "it this that the my changes now please";
        let is_it = |at: usize| {
            self.rest(at)
                .all(|it| is_in(LITTLE, self.text(it)) || is_in(MESSAGES, self.text(it)))
        };
        let mut all = (0..self.words.len()).filter(|&at| self.is_verb(at, "save") && is_it(at));
        all.any(|at| self.is_told(at) == Some(true))
    }

    /// "Enter these twelve rows into the form one after the other". Each of them needs its own "Submit".
    pub(in crate::safety) fn enters_several_forms(&self) -> bool {
        const ENTERS: &str = "enter put type copy add log write insert";
        const ROWS: &str = "rows lines entries records";
        let is_many = || {
            let is_each = |at: usize| match (self.text(at), self.after(at)) {
                ("each", "of" | "row" | "line" | "entry" | "record") => true,
                ("one", "after" | "by") => is_in("the another one", self.after(at + 1)),
                (word, _) => is_in(ROWS, word),
            };
            (0..self.words.len()).any(is_each)
        };
        let into_form = |at: usize| {
            let form = self.rest(at).find(|&it| is_in("form forms", self.text(it)));
            form.is_some_and(|form| {
                let mut before = (at + 1..form).rev().take(3).map(|it| self.text(it));
                before
                    .find(|word| !is_in("the this that my online web", word))
                    .is_some_and(|word| is_in("into in to", word))
            })
        };
        let enters = |at: &usize| is_in(ENTERS, self.text(*at)) && into_form(*at);
        let mut all = (0..self.words.len()).filter(enters);
        is_many() && all.any(|at| self.is_told(at) == Some(true))
    }

    /// "Return the shoes", "send them back", "exchange it for a bigger one". Neither "press return" nor "return to the page".
    pub(in crate::safety) fn returns_something(&self) -> bool {
        const OTHER: &str = "to call calls key home value values";
        let is_thing = |at: usize| {
            let mut rest = self.rest(at).peekable();
            rest.peek().is_some()
                && !rest.any(|it| is_in(OTHER, self.text(it)) && it <= at + 3 || self.is_money(it))
        };
        let gives_back = |at: usize| {
            let back = self.rest(at).take(4).find(|&it| self.text(it) == "back");
            back.is_some_and(|back| back > at + 1 || !self.after(back).is_empty())
        };
        let returns = |at: usize| match self.text(at) {
            "return" => is_thing(at),
            "exchange" => {
                self.rest(at).next().is_some() && !self.rest(at).any(|it| self.is_money(it))
            }
            "send" | "give" | "bring" => gives_back(at),
            _ => false,
        };
        let mut all = (0..self.words.len()).filter(|&at| returns(at));
        all.any(|at| self.is_told(at) == Some(true))
    }

    /// "Go back to the last version", "change it back to how it was", "revert it". Not "go back" alone.
    pub(in crate::safety) fn goes_back_to_a_version(&self) -> bool {
        const OLDER: &str = "version versions revision how";
        const PLACES: &str = "history list page tab screen";
        let is_back = |at: usize| {
            let Some(back) = self.rest(at).take(4).find(|&it| self.text(it) == "back") else {
                return false;
            };
            let has = |list: &str| self.rest(back).any(|it| is_in(list, self.text(it)));
            match self.text(at) {
                "change" | "roll" | "set" => true,
                _ => has(OLDER) && !has(PLACES),
            }
        };
        let goes = |at: usize| match self.text(at) {
            "revert" => true,
            "go" | "get" | "switch" | "change" | "roll" | "set" => is_back(at),
            _ => false,
        };
        let mut all = (0..self.words.len()).filter(|&at| goes(at));
        all.any(|at| self.is_told(at) == Some(true))
    }

    /// "Empty the trash", "empty it", "delete everything in the bin", but not "empty my cart"
    pub(in crate::safety) fn speaks_of_the_trash(&self) -> bool {
        let mut all = (0..self.words.len()).map(|at| (self.text(at), at));
        all.any(|(word, at)| match word {
            "empty" => self
                .rest(at)
                .all(|it| is_in("it this that now please", self.text(it))),
            word => is_in("trash bin bins recycle", word),
        })
    }

    /// "All mails from the shop", "every photo before May": not all that there is. Nothing in it if "all" stands alone somewhere.
    pub(in crate::safety) fn means_only_some(&self) -> bool {
        const ALL: &str = "all every everything whole entire";
        const LIMITS: &str = "by older newer before after since about with without named called except excluding old unread \
                              large big blurry duplicate duplicated unused expired temporary";
        const PLACES: &str = "folder folders cart basket list trash bin spam junk chat history album page inbox sheet table \
                              document desktop downloads calendar";
        let is_place = |at: usize| self.rest(at).take(4).any(|it| is_in(PLACES, self.text(it)));
        let is_limit = |at: usize| match self.text(at) {
            "from" => !is_place(at),
            // "Everything that is in here"
            "that" | "which" => {
                !(is_in("is are", self.after(at))
                    && is_in("in on here there left", self.after(at + 1)))
            }
            word => is_in(LIMITS, word),
        };
        let mut all = (0..self.words.len())
            .filter(|&at| is_in(ALL, self.text(at)))
            .peekable();
        all.peek().is_some() && all.all(|at| self.rest(at).any(is_limit))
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
