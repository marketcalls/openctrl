//! What a person says about how openctrl decides: "use AI only", "decisions first", "take the decisions from Jev", "which way do you
//! decide", and "use the key I copied". None of it needs an AI, or nobody could leave a way that does not work.
//!
//! Only a whole sentence counts. "Sort first the mails from today" is an order.

use crate::decisions::{Deciding, DecisionsFrom, KeyOf};
use crate::spoken::{plain_words, usual::sounds_like};
use crate::{Wish, indian};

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

/// Where decisions come from, as people say it. Most of them name the model and not the way to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// At Google, or over OpenRouter if only that key is there.
    Gemini,
    /// At OpenAI, or over OpenRouter if only that key is there.
    OpenAi,
    Exactly(DecisionsFrom),
    /// The first one for which there is a key.
    Any,
}

impl Source {
    /// Nothing if openctrl chooses. `keys` are those that are there.
    pub fn with(self, keys: &[KeyOf]) -> Option<DecisionsFrom> {
        let (itself, over) = match self {
            Source::Gemini => (DecisionsFrom::Gemini, DecisionsFrom::GeminiOverOpenRouter),
            Source::OpenAi => (DecisionsFrom::OpenAi, DecisionsFrom::OpenAiOverOpenRouter),
            Source::Exactly(from) => return Some(from),
            Source::Any => return None,
        };
        let has_key = |it: DecisionsFrom| keys.contains(&it.key());
        let is_over = !has_key(itself) && has_key(over);
        Some(if is_over { over } else { itself })
    }
}

/// What people call them. Nobody who listens for a living knows the name of a small model.
const NAMES: [(&str, Source); 6] = [
    ("gemini", Source::Gemini),
    ("google", Source::Gemini),
    ("google gemini", Source::Gemini),
    ("openai", Source::OpenAi),
    ("jev", JEV),
    // The first one of the three there.
    (
        "openrouter",
        Source::Exactly(DecisionsFrom::GeminiOverOpenRouter),
    ),
];
const JEV: Source = Source::Exactly(DecisionsFrom::JevOverOpenRouter);
/// What a speech service makes of it: first names. So that counts only if it was spoken, and only where decisions come from.
const HEARD_AS_JEV: [&str; 5] = ["jeff", "jef", "geoff", "jeb", "gev"];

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

/// "Take the decisions from Jev", "use Gemini for the decisions", "let Jev decide".
fn source(words: &[&str], is_spoken: bool) -> Option<Source> {
    let name = match words {
        ["take" | "get" | "use" | "fetch", rest @ ..] => {
            let of_it = |rest: &[&str]| -> Option<usize> {
                let begin = usize::from(matches!(rest, ["the" | "your" | "my", ..]));
                matches!(
                    rest.get(begin..begin + 2)?,
                    ["decisions" | "decision", "from" | "of"]
                )
                .then_some(begin + 2)
            };
            match (of_it(rest), rest) {
                (Some(begin), _) => &rest[begin..],
                (
                    None,
                    [name @ .., "for", "decisions"]
                    | [name @ .., "for", "the" | "your", "decisions"],
                ) => name,
                _ => return None,
            }
        }
        ["ask", name @ .., "for", "the", "decisions"] | ["let", name @ .., "decide"] => name,
        _ => return None,
    };
    let heard = is_spoken && !matches!(words, ["let", ..]);
    named(name, heard)
}

/// `heard` says that a first name that sounds like it can be meant, too.
pub(crate) fn named(name: &[&str], heard: bool) -> Option<Source> {
    if let ["any", ..] | ["whatever" | "wherever" | "whoever", ..] = name {
        let rest = &name[1..];
        let fits = matches!(
            rest,
            [] | ["of", "them"] | ["has", "a", "key"] | ["is", "there"] | ["you", "want" | "like"]
        );
        return fits.then_some(Source::Any);
    }
    let over = name
        .iter()
        .position(|it| ["over", "through", "via", "by"].contains(it));
    let Some(over) = over else {
        return one(name, heard);
    };
    let (model, router) = (one(&name[..over], heard)?, one(&name[over + 1..], false)?);
    if router != one(&["openrouter"], false)? {
        return None;
    }
    Some(Source::Exactly(match model {
        Source::Gemini => DecisionsFrom::GeminiOverOpenRouter,
        Source::OpenAi => DecisionsFrom::OpenAiOverOpenRouter,
        JEV => DecisionsFrom::JevOverOpenRouter,
        _ => return None,
    }))
}

fn one(name: &[&str], heard: bool) -> Option<Source> {
    if let [one] = name
        && heard
        && HEARD_AS_JEV.contains(one)
    {
        return Some(JEV);
    }
    let name = name.concat();
    let apart = |(called, source): &(&str, Source)| {
        let called = called.replace(' ', "");
        let apart = sounds_like(&name, &called)?;
        // Of so few letters, each one counts.
        (apart == 0 || called.len() > 4).then_some((apart, *source))
    };
    let near: Vec<_> = NAMES.iter().filter_map(apart).collect();
    let (least, source) = *near.iter().min_by_key(|it| it.0)?;
    let is_clear = near.iter().all(|it| it.1 == source || it.0 > least);
    is_clear.then_some(source)
}

/// "Use the key I copied", "use the Google key that I copied", "use the key on the clipboard for OpenAI", "forget my Google key".
fn key(words: &[&str]) -> Option<AboutDeciding> {
    if let ["forget", "my" | "the", rest @ ..] = words {
        let name = match rest {
            ["key", "for" | "of" | "from", name @ ..] | [name @ .., "key"] => name,
            _ => return None,
        };
        return Some(AboutDeciding::ForgetKey(company(name)?));
    }
    let ["use" | "take" | "keep" | "add", rest @ ..] = words else {
        return None;
    };
    let rest = match rest {
        ["the" | "my" | "this" | "that", rest @ ..] => rest,
        _ => rest,
    };
    let is_copied = rest.first() == Some(&"copied");
    let rest = rest.strip_prefix(&["copied"]).unwrap_or(rest);
    let at = rest.iter().position(|it| *it == "key")?;
    let (before, behind) = (&rest[..at], &rest[at + 1..]);
    let behind = match behind {
        behind if is_copied => behind,
        ["i", "copied", behind @ ..]
        | ["i", "just" | "have", "copied", behind @ ..]
        | ["ive", "copied", behind @ ..]
        | ["ive", "just", "copied", behind @ ..]
        | ["that", "i", "copied", behind @ ..]
        | ["that", "i", "just" | "have", "copied", behind @ ..]
        | ["that", "ive", "copied", behind @ ..]
        | ["which", "i", "copied", behind @ ..]
        | ["from" | "on" | "in", "the" | "my", "clipboard", behind @ ..]
        | ["that", "is", "on", "the" | "my", "clipboard", behind @ ..]
        | ["thats", "on", "the" | "my", "clipboard", behind @ ..] => behind,
        _ => return None,
    };
    let name = match (before, behind) {
        ([], [] | ["for", "decisions"] | ["for", "the", "decisions"]) => {
            return Some(AboutDeciding::CopiedKey(None));
        }
        ([], ["for" | "with", name @ ..]) => name,
        (name, []) => name,
        _ => return None,
    };
    Some(AboutDeciding::CopiedKey(Some(company(name)?)))
}

/// Whose key a name stands for. Nobody can say that of a model that only a router has.
pub(crate) fn company(name: &[&str]) -> Option<KeyOf> {
    match one(name, false)? {
        Source::Gemini => Some(KeyOf::Google),
        Source::OpenAi => Some(KeyOf::OpenAi),
        Source::Exactly(from) => Some(from.key()),
        Source::Any => None,
    }
}

#[cfg(test)]
mod tests;
