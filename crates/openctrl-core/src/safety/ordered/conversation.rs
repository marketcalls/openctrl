//! "Chat with Kim until you have agreed on a day." Whoever says that wants every answer to get one, without another order.

use super::{Gap, Request, is_in};

const TALK: &str = "chat conversation discussion";
/// Whoever says it to openctrl itself wants to hear something.
const OURSELVES: &str = "me us myself you yourself openctrl it this that them";

impl Request {
    /// Whether it asks to write back and forth with somebody.
    pub(in crate::safety) fn holds_a_conversation(&self) -> bool {
        let begins = (0..self.words.len()).rev().find(|&at| self.converses(at));
        begins.is_some_and(|at| !(at + 1..self.words.len()).any(|later| self.ends_the_talk(later)))
    }

    fn converses(&self, at: usize) -> bool {
        let word = self.text(at);
        let is_asked = self.is_verb_here(at) && self.is_told(at) == Some(true);
        is_asked
            && match word {
                "chat" | "negotiate" | "bargain" | "haggle" | "discuss" => {
                    self.is_with_somebody(at)
                }
                "talk" | "speak" => {
                    is_in("to with", self.text(at + 1)) && self.is_a_partner(at + 2)
                }
                "have" | "hold" => self.is_a_talk(at) && self.is_with_somebody(at),
                "continue" | "resume" | "carry" | "go" | "keep" | "take" => {
                    self.goes_on_talking(at)
                }
                "find" | "agree" | "settle" => {
                    self.is_with_somebody(at) && (word != "find" || self.names_a_time(at))
                        || self.names_a_time(at) && self.has_asked_somebody(at)
                }
                "convince" | "persuade" => self.is_a_partner(at + 1),
                "write" | "ask" | "message" | "text" | "tell" | "answer" | "reply" => {
                    self.until_they_agree(at)
                }
                _ => false,
            }
    }

    /// "Open the chat with Kim" and "I chat with Kim every day" ask for nothing of this kind.
    fn is_verb_here(&self, at: usize) -> bool {
        const LEADS: &str =
            "to and then please just can could you now kindly also so or lets first";
        const WISHES: &str = "want need like love wanna";
        let before = self.before(at);
        let wishes_for_themselves = before == "to"
            && is_in(WISHES, self.before(at - 1))
            && is_in("i we", self.before(at - 2));
        (before.is_empty() || is_in(LEADS, before)) && !wishes_for_themselves
    }

    /// The words behind this one, up to the end of the sentence.
    fn to_the_end(&self, at: usize) -> impl Iterator<Item = usize> {
        let ends = move |&next: &usize| self.words[next - 1].gap >= Gap::Stop;
        let end = (at + 1..self.words.len()).find(ends);
        at + 1..end.unwrap_or(self.words.len())
    }

    fn is_a_partner(&self, at: usize) -> bool {
        !self.text(at).is_empty() && !is_in(OURSELVES, self.text(at))
    }

    /// "Agree on a day with Kim"
    fn is_with_somebody(&self, at: usize) -> bool {
        const NEAR: usize = 8;
        let mut near = self.to_the_end(at).take(NEAR);
        near.any(|it| self.text(it) == "with" && self.is_a_partner(it + 1))
    }

    /// "Find a time", "agree on a day"
    fn names_a_time(&self, at: usize) -> bool {
        const NEAR: usize = 4;
        let mut near = self.to_the_end(at).take(NEAR);
        near.any(|it| is_in("time day date slot place price", self.text(it)))
    }

    /// "Ask Kim whether she comes, and agree on a time": it stands before this place.
    fn has_asked_somebody(&self, at: usize) -> bool {
        const ASKS: &str = "ask write message text tell mail email contact";
        (0..at).any(|it| is_in(ASKS, self.text(it)) && self.is_told(it) == Some(true))
    }

    /// "Have a long chat"
    fn is_a_talk(&self, at: usize) -> bool {
        const NEAR: usize = 4;
        self.to_the_end(at)
            .take(NEAR)
            .any(|it| is_in(TALK, self.text(it)))
    }

    /// "Go on with the conversation", "keep chatting", "take over the chat"
    fn goes_on_talking(&self, at: usize) -> bool {
        const DOING: &str = "chatting writing answering replying talking texting messaging";
        const NEAR: usize = 5;
        let next = self.text(at + 1);
        let has_part = match self.text(at) {
            "carry" | "go" => next == "on",
            "take" => next == "over",
            _ => true,
        };
        let mut near = self.to_the_end(at).take(NEAR);
        has_part && near.any(|it| is_in(DOING, self.text(it)) || is_in(TALK, self.text(it)))
    }

    /// "Write to Kim until she agrees". In "ask Kim and wait until she answers" one message is enough.
    fn until_they_agree(&self, at: usize) -> bool {
        const SETTLED: &str = "agree agrees agreed settled agreement yes accept accepts accepted confirm confirms confirmed";
        const NEAR: usize = 8;
        let rest: Vec<usize> = self.to_the_end(at).collect();
        let Some(until) = rest.iter().position(|&it| self.text(it) == "until") else {
            return false;
        };
        let waits = rest[..until]
            .iter()
            .any(|&it| is_in("wait waits waiting", self.text(it)));
        let mut near = rest[until..].iter().take(NEAR);
        !waits && near.any(|&it| is_in(SETTLED, self.text(it)))
    }

    /// "Stop chatting", "no more messages", "don't write to her any more"
    fn ends_the_talk(&self, at: usize) -> bool {
        const WRITES: &str = "chat talk write message text reply answer send";
        const DOING: &str = "chatting writing answering replying talking texting messaging sending conversation chat";
        let word = self.text(at);
        let is_no = is_in(WRITES, word) && self.is_told(at) == Some(false);
        let stops = is_in("stop end finish", word)
            && self.is_told(at) == Some(true)
            && self
                .to_the_end(at)
                .take(3)
                .any(|it| is_in(DOING, self.text(it)));
        let no_more = word == "no"
            && self.text(at + 1) == "more"
            && is_in("messages texts replies answers", self.text(at + 2));
        is_no || stops || no_more
    }
}
