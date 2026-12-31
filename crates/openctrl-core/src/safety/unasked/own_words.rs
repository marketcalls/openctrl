//! "Team group-la standup cancel nu message podu": no list has every word with which people order a message, least of all where they
//! mix two languages. But what stands in the field is what they just said, and nobody else can have made that up.

use super::super::Told;
use super::super::meaning::Kind;
use super::super::names;
use super::super::ordered::Request;
use super::act::Act;
use super::has_any;
use crate::indian::{language, orders};
use crate::safety::Question;

impl Question {
    /// Whether a message goes out that consists of the person's own words. Only for the languages of India: the lists for English
    /// know its verbs, and a request without one wants something else.
    pub(super) fn says_what_they_said(&self, act: &Act, told: &Told, request: &Request) -> bool {
        let Some(said) = told.words.as_deref().filter(|it| language::is_spoken(it)) else {
            return false;
        };
        if act.kind != Kind::Send
            || !self.needs.is_message
            || request.holds_back(&Kind::Send.asked_with())
        {
            return false;
        }
        let message = words(&self.message());
        let has = |all: &[String], word: &str| all.iter().any(|it| is_the_same(it, word));
        let all = words(said);
        let own = message.iter().filter(|word| has(&all, word)).count();
        own > 0
            && own * 2 >= message.len()
            && !orders::holds_a_message_back(said, |word| has(&message, word))
    }

    /// What stands in the fields of the window, without those that search.
    fn message(&self) -> String {
        let target = &self.pending.target;
        let searches = |name: &str| has_any(&names::read(name).words, "search find filter");
        let fields = target.fields.iter().filter(|it| !searches(&it.name));
        let mut texts: Vec<&str> = fields.map(|it| it.content.as_str()).collect();
        if texts.is_empty() {
            texts.extend(target.control.as_ref().and_then(|it| it.value.as_deref()));
        }
        texts.join(" ")
    }
}

fn words(text: &str) -> Vec<String> {
    let words = text
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()));
    words
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// These languages hang "that", "to" and the like onto the word, and nobody spells them the same way in Latin letters.
fn is_the_same(a: &str, b: &str) -> bool {
    const SHORTEST: usize = 3;
    let shared = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
    let shorter = a.chars().count().min(b.chars().count());
    a == b || shared >= SHORTEST && shared * 3 >= shorter * 2
}
