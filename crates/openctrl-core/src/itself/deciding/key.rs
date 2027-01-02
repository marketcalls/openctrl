//! Keys, as people speak of them: one that they copied, one that they want to add, and one that openctrl has to forget.

use super::source::one;
use super::{AboutDeciding, Source};
use crate::decisions::KeyOf;

/// "Use the key I copied", "forget my Google key", "how do I add a key". Without "API", which changes nothing.
pub(super) fn key(words: &[&str]) -> Option<AboutDeciding> {
    forgets(words)
        .or_else(|| copied(words))
        .or_else(|| adds(words))
}

/// Only by its company, or the wrong one could be gone.
fn forgets(words: &[&str]) -> Option<AboutDeciding> {
    let (["forget" | "remove" | "delete", "my" | "the", rest @ ..]
    | ["throw", "away", "my" | "the", rest @ ..]) = words
    else {
        return None;
    };
    let name = match rest {
        ["key", "for" | "of" | "from", name @ ..] | [name @ .., "key"] => name,
        _ => return None,
    };
    Some(AboutDeciding::ForgetKey(company(name)?))
}

/// "Use the key I copied", "save the Google key that I've just copied", "use the key on the clipboard for OpenAI", "I copied the key".
fn copied(words: &[&str]) -> Option<AboutDeciding> {
    let (rest, says_it_first) = match words {
        [
            "use" | "take" | "keep" | "add" | "save" | "store" | "remember",
            rest @ ..,
        ]
        | ["here", "is", rest @ ..]
        | ["heres", rest @ ..] => (rest, false),
        ["the" | "my", ..] => (words, false),
        // "I" is gone by now, as in "I want".
        _ => (did_copy(words)?, true),
    };
    let rest = match rest {
        ["the" | "my" | "this" | "that" | "a", rest @ ..] => rest,
        _ => rest,
    };
    let rest = match says_it_first {
        true => rest,
        false => rest.strip_prefix(&["copied"]).unwrap_or(rest),
    };
    let is_copied = says_it_first || words.contains(&"copied") && !is_told_behind(rest);
    let at = rest.iter().position(|it| *it == "key")?;
    let (before, behind) = (&rest[..at], &rest[at + 1..]);
    let behind = match is_copied {
        true => behind,
        false => without_where_it_is(behind)?,
    };
    let name = match (before, behind) {
        ([], [] | ["for", "decisions"] | ["for", "the", "decisions"]) => {
            return Some(AboutDeciding::CopiedKey(None));
        }
        ([], ["for" | "with" | "from" | "of", name @ ..]) => name,
        (name, []) => name,
        _ => return None,
    };
    Some(AboutDeciding::CopiedKey(Some(company(name)?)))
}

/// "The key I copied", and not "the copied key".
fn is_told_behind(rest: &[&str]) -> bool {
    let key = rest.iter().position(|it| *it == "key");
    let copied = rest.iter().position(|it| *it == "copied");
    copied > key
}

/// What stands behind "copied", if that is what they did: "I've just copied the key".
fn did_copy<'a, 'b>(words: &'a [&'b str]) -> Option<&'a [&'b str]> {
    let words = match words {
        ["i", "have", rest @ ..] | ["have" | "ive" | "i", rest @ ..] => rest,
        _ => words,
    };
    let words = words.strip_prefix(&["just"]).unwrap_or(words);
    words.strip_prefix(&["copied"])
}

/// What follows on "... I copied" and "... on the clipboard".
fn without_where_it_is<'a, 'b>(behind: &'a [&'b str]) -> Option<&'a [&'b str]> {
    let clause = match behind {
        ["that" | "which", rest @ ..] => rest,
        _ => behind,
    };
    match clause {
        ["from" | "on" | "in", "the" | "my", "clipboard", rest @ ..]
        | ["is", "on", "the" | "my", "clipboard", rest @ ..]
        | ["thats", "on", "the" | "my", "clipboard", rest @ ..] => Some(rest),
        ["i" | "ive", ..] => did_copy(clause),
        _ => None,
    }
}

/// "Add my Google key", "how do I add a key". They hear how, because nobody can say a key aloud.
fn adds(words: &[&str]) -> Option<AboutDeciding> {
    let (rest, needs_name) = match words {
        ["how", "do" | "can", "i", "add" | "enter", rest @ ..]
        | ["add" | "enter", rest @ ..]
        | ["set", "up", rest @ ..] => (rest, false),
        ["use" | "have", rest @ ..] => (rest, true),
        _ => return None,
    };
    let ["my" | "a" | "an" | "the", name @ .., "key"] = rest else {
        return None;
    };
    match name {
        [] => (!needs_name).then_some(AboutDeciding::AddKey(None)),
        name => Some(AboutDeciding::AddKey(Some(company(name)?))),
    }
}

/// Whose key a name stands for. Nobody can say that of a model that only a router has.
pub(crate) fn company(name: &[&str]) -> Option<KeyOf> {
    match one(name, false)? {
        Source::Gemini => Some(KeyOf::Google),
        Source::OpenAi => Some(KeyOf::OpenAi),
        Source::Exactly(from) => Some(from.key()),
        Source::Any | Source::HeardAsJev => None,
    }
}
