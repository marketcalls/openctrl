//! What a person says about how openctrl decides: "use AI only", "decisions first", "take the decisions from Jev", "which way do you
//! decide", and "use the key I copied". None of it needs an AI, or nobody could leave a way that does not work.
//!
//! Only a whole sentence counts. "Sort first the mails from today" is an order.

mod key;
mod source;

use crate::decisions::{Deciding, KeyOf};
use crate::spoken::plain_words;
use crate::{Wish, indian};
pub(crate) use key::company;
use key::key;
pub use source::Source;
pub(crate) use source::named;
use source::source;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutDeciding {
    /// In this way from now on.
    Way(Deciding),
    /// The decisions come from there from now on.
    From(Source),
    /// What is on now, with the AI.
    Which,
    /// It is on the clipboard. The company only if they named it.
    CopiedKey(Option<KeyOf>),
    /// Away from the key store.
    ForgetKey(KeyOf),
}

pub(super) fn about_deciding(wish: &Wish) -> Option<AboutDeciding> {
    let texts = [wish.in_english(), &*wish.words];
    texts.into_iter().find_map(|text| {
        read(text, wish.spoken)
            .or_else(|| indian::deciding::read(text, wish.spoken))
            .or_else(|| verb_last(text, wish.spoken))
    })
}

/// "AI only use pannu", "decisions first karo".
fn verb_last(text: &str, is_spoken: bool) -> Option<AboutDeciding> {
    let text = indian::without_do(indian::itself::without_from_now_on(text))?;
    let text = text.strip_suffix(" use").unwrap_or(&text);
    read(&format!("use {text}"), is_spoken)
}

fn read(text: &str, is_spoken: bool) -> Option<AboutDeciding> {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let words = without_manners(&words);
    if asks(words) {
        return Some(AboutDeciding::Which);
    }
    key(words)
        .or_else(|| Some(AboutDeciding::From(source(words, is_spoken)?)))
        .or_else(|| Some(AboutDeciding::Way(way(words)?)))
}

/// What is around it and changes nothing. Not "only", and not "for this": that would be for one time.
fn without_manners<'a, 'b>(words: &'a [&'b str]) -> &'a [&'b str] {
    const BEFORE: [&str; 14] = [
        "please", "now", "ok", "okay", "hey", "can", "could", "you", "just", "then", "and", "i",
        "want", "to",
    ];
    const BEHIND: [&[&str]; 7] = [
        &["please"],
        &["now"],
        &["again"],
        &["instead"],
        &["from", "now", "on"],
        &["for", "everything"],
        &["always"],
    ];
    let first = words.iter().position(|word| !BEFORE.contains(word));
    let mut words = &words[first.unwrap_or(words.len())..];
    while let Some(rest) = BEHIND.iter().find_map(|it| words.strip_suffix(*it)) {
        words = rest;
    }
    words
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
                "decisions",
                "from"
            ]
    )
}

/// The five ways by their names, and some that say the same.
fn way(words: &[&str]) -> Option<Deciding> {
    let (name, has_verb) = match words {
        ["use" | "take" | "choose" | "pick" | "select", name @ ..]
        | ["switch" | "change" | "go", "to", name @ ..]
        | ["go" | "switch" | "change", "back", "to", name @ ..]
        | ["work" | "decide", "with", name @ ..]
        | [
            "set" | "change",
            "the" | "your",
            "way" | "mode",
            "to",
            name @ ..,
        ]
        | [
            "set" | "change",
            "the" | "your",
            "way",
            "you",
            "decide",
            "to",
            name @ ..,
        ]
        | ["decide", name @ ..] => (name, true),
        name => (name, false),
    };
    let name = name.strip_prefix(&["the"]).unwrap_or(name);
    let name = name.strip_suffix(&["mode"]).unwrap_or(name);
    Some(match name {
        ["ai", "only"] => Deciding::AiOnly,
        ["only" | "just", "ai"] | ["ai", "alone"] if has_verb => Deciding::AiOnly,
        ["only" | "just", "the" | "my", "ai"] | ["ai", "by", "itself"] if has_verb => {
            Deciding::AiOnly
        }
        ["ai", "only", "as" | "like", "before"] => Deciding::AiOnlyAsBefore,
        ["ai", "only", "the", "old", "way"] => Deciding::AiOnlyAsBefore,
        ["only" | "just", "ai", "as" | "like", "before"]
        | ["only" | "just", "the", "ai", "as" | "like", "before"]
            if has_verb =>
        {
            Deciding::AiOnlyAsBefore
        }
        ["decisions" | "decision", "first"] => Deciding::DecisionsFirst,
        [
            "ai",
            "and" | "with" | "plus",
            "decisions" | "decision",
            rest @ ..,
        ]
        | ["ai", "and" | "with" | "plus", "the", "decisions", rest @ ..]
        | ["decisions", "and" | "with" | "plus", "ai", rest @ ..] => match rest {
            ["together"] | ["at", "the", "same", "time"] => Deciding::Together,
            [] if has_verb => Deciding::DecisionsFirst,
            _ => return None,
        },
        // "AI + Decisions", as the window has it. The sign is no word.
        ["ai", "decisions"] => Deciding::DecisionsFirst,
        ["a", "decision", "model"] | ["decision", "model" | "models"] if has_verb => {
            Deciding::DecisionsFirst
        }
        // "Go to decisions" and "select the decisions" are about a page.
        ["decisions"] if matches!(words, ["use", ..] | ["work" | "decide", "with", ..]) => {
            Deciding::DecisionsFirst
        }
        ["sort" | "sorting", "first"] => Deciding::SortFirst,
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
