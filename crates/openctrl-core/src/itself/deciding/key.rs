//! A key that somebody copied, and one that openctrl has to forget.

use super::source::one;
use super::{AboutDeciding, Source};
use crate::decisions::KeyOf;

/// "Use the key I copied", "use the Google key that I copied", "use the key on the clipboard for OpenAI", "forget my Google key".
pub(super) fn key(words: &[&str]) -> Option<AboutDeciding> {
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
