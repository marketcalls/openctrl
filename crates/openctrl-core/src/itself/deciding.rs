//! What a person says about how openctrl decides: "use AI only", "decisions first", "take the decisions from Jev", "which way do you
//! decide", and "use the key I copied". None of it needs an AI, or nobody could leave a way that does not work.
//!
//! Only a whole sentence counts. "Sort first the mails from today" is an order.
//!
//! Where something else can be meant, only [`can_only_be_about_deciding`] counts.

mod key;
mod source;
mod way;

use crate::decisions::{Deciding, KeyOf};
use crate::spoken::plain_words;
use crate::{Wish, indian};
pub(crate) use key::company;
use key::key;
pub use source::Source;
pub(crate) use source::named;
use source::source;
use way::{way, with_a_source};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutDeciding {
    /// In this way from now on.
    Way(Deciding),
    /// The decisions come from there from now on.
    From(Source),
    /// Both at once.
    WayFrom(Deciding, Source),
    /// As it was before the last choice. Whoever says "undo that" means it only right behind one.
    AsBefore,
    /// What is on now, with the AI.
    Which,
    /// It is on the clipboard. The company only if they named it.
    CopiedKey(Option<KeyOf>),
    /// How they give openctrl one. The company only if they named it.
    AddKey(Option<KeyOf>),
    /// Away from the key store.
    ForgetKey(KeyOf),
}

impl AboutDeciding {
    /// Something that can be taken back.
    pub fn is_a_choice(self) -> bool {
        use AboutDeciding::{AsBefore, From, Way, WayFrom};
        matches!(self, Way(_) | From(_) | WayFrom(..) | AsBefore)
    }

    /// It was heard as a first name, and may be one.
    pub fn is_a_guess(self) -> bool {
        use AboutDeciding::{From, WayFrom};
        matches!(
            self,
            From(Source::HeardAsJev) | WayFrom(_, Source::HeardAsJev)
        )
    }
}

pub fn about_deciding(wish: &Wish) -> Option<AboutDeciding> {
    said(wish).map(|(about, _)| about)
}

/// Whether nothing else can be meant. While a task runs, as an answer to the AI, and behind a text that was just typed, only such a
/// sentence is for openctrl. "And sort first" and "just use the decisions" belong to the order.
pub fn can_only_be_about_deciding(wish: &Wish) -> bool {
    said(wish).is_some_and(|(_, is_clear)| is_clear)
}

/// What they said about it, and whether nothing else can be meant.
fn said(wish: &Wish) -> Option<(AboutDeciding, bool)> {
    let own = in_any_language(&wish.words, wish.spoken);
    // Their own words got lost, so nobody knows whether "sort first" was the name of a way or an order.
    let own = own.filter(|(_, is_clear)| *is_clear || wish.translated_from.is_none());
    own.or_else(|| {
        let translated = in_any_language(wish.english.as_deref()?, wish.spoken)?;
        // "पहले sort करो" is "sort first" in English, and an order.
        let is_named = match translated.0 {
            AboutDeciding::Way(way) | AboutDeciding::WayFrom(way, _) => {
                indian::deciding::names(way, &wish.words)
            }
            _ => true,
        };
        is_named.then_some(translated)
    })
}

fn in_any_language(text: &str, is_spoken: bool) -> Option<(AboutDeciding, bool)> {
    read(text, is_spoken)
        .or_else(|| indian::deciding::read(text, is_spoken))
        .or_else(|| verb_last(text, is_spoken))
}

/// "AI only use pannu", "decisions first karo".
fn verb_last(text: &str, is_spoken: bool) -> Option<(AboutDeciding, bool)> {
    let text = indian::without_do(indian::itself::without_from_now_on(text))?;
    let name = text.strip_suffix(" use");
    let (about, is_clear) = read(&format!("use {}", name.unwrap_or(&text)), is_spoken)?;
    Some((about, is_clear && name.is_some()))
}

fn read(text: &str, is_spoken: bool) -> Option<(AboutDeciding, bool)> {
    let words = plain_words(text);
    let words = with_short_names(&words);
    if let Some((way, is_clear)) = way(&words) {
        return Some((AboutDeciding::Way(way), is_clear)); // "no decisions" begins with a word that the next step takes away
    }
    let (words, goes_on) = without_manners(&words);
    let found = one_thing(words, is_spoken).or_else(|| {
        let (rest, _) = without_manners(words.strip_prefix(&["just"])?);
        let (about, _) = one_thing(rest, is_spoken)?;
        Some((about, false))
    });
    found.map(|(about, is_clear)| (about, is_clear && !goes_on))
}

fn one_thing(words: &[&str], is_spoken: bool) -> Option<(AboutDeciding, bool)> {
    if asks(words) {
        return Some((AboutDeciding::Which, words.contains(&"you")));
    }
    let key = || {
        let about = key(words)?;
        // "Add the key I copied" can be about a form that the AI fills in.
        let is_clear = matches!(words, ["use" | "take" | "forget", ..])
            && !matches!(about, AboutDeciding::AddKey(_));
        Some((about, is_clear))
    };
    let source = || {
        let source = source(words, is_spoken)?;
        let is_clear = source != Source::HeardAsJev && matches!(words, ["take" | "use", ..]);
        Some((AboutDeciding::From(source), is_clear))
    };
    let way = || way(words).map(|(way, is_clear)| (AboutDeciding::Way(way), is_clear));
    key()
        .or_else(source)
        .or_else(way)
        .or_else(|| with_a_source(words, is_spoken))
}

/// "A.I." is "AI", and an API key is a key. Nobody who listens writes these the same way each time.
fn with_short_names(words: &[String]) -> Vec<&str> {
    let (mut all, mut rest) = (Vec::with_capacity(words.len()), words);
    while let Some((first, behind)) = rest.split_first() {
        let begins = |letters: &[&str]| {
            let same = |(word, letter): (&String, &&str)| word == letter;
            rest.len() >= letters.len() && rest.iter().zip(letters).all(same)
        };
        let (word, more) = match () {
            () if begins(&["a", "p", "i", "key"]) => ("key", 3),
            () if begins(&["api", "key"]) => ("key", 1),
            () if begins(&["a", "i"]) => ("ai", 1),
            () => (&**first, 0),
        };
        all.push(word);
        rest = &behind[more..];
    }
    all
}

/// What is around it and changes nothing, and whether one of these goes on with what was said before. Not "only", and not "for this":
/// that would be for one time.
fn without_manners<'a, 'b>(words: &'a [&'b str]) -> (&'a [&'b str], bool) {
    const BEFORE: [&str; 14] = [
        "please", "now", "ok", "okay", "hey", "can", "could", "you", "i", "want", "to", "id",
        "would", "like",
    ];
    const GOES_ON: [&str; 4] = ["then", "and", "no", "actually"];
    const BEHIND: [&[&str]; 7] = [
        &["please"],
        &["now"],
        &["again"],
        &["instead"],
        &["from", "now", "on"],
        &["for", "everything"],
        &["always"],
    ];
    let is_one = |word: &&str| BEFORE.contains(word) || GOES_ON.contains(word);
    let first = words.iter().position(|word| !is_one(word));
    let (before, mut words) = words.split_at(first.unwrap_or(words.len()));
    while let Some(rest) = BEHIND.iter().find_map(|it| words.strip_suffix(*it)) {
        words = rest;
    }
    (words, before.iter().any(|word| GOES_ON.contains(word)))
}

fn asks(words: &[&str]) -> bool {
    matches!(
        words,
        [
            "which" | "what",
            "way",
            "do",
            "you",
            "decide" | "use" | "work"
        ] | ["which" | "what", "way", "are", "you", "deciding" | "using"]
            | ["how", "do", "you", "decide"]
            | ["how", "are", "you", "deciding"]
            | ["how", "do", "you", "decide", "things" | "what", "to", "do"]
            | ["what", "are", "you", "using"]
            | ["who", "decides"]
            | ["who", "makes", "the", "decisions"]
            | ["where", "do", "the" | "your", "decisions", "come", "from"]
            | [
                "where",
                "do",
                "you",
                "get" | "take",
                "the" | "your",
                "decisions"
            ]
            | [
                "where",
                "do",
                "you",
                "get" | "take",
                "the" | "your",
                "decisions",
                "from"
            ]
    )
}

#[cfg(test)]
mod tests;
