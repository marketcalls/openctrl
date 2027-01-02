//! "Delete all pictures" and "get rid of that": sentences that delete something and do not say which one.

use super::said::kind;
use super::{Search, Which};
use crate::command::bare;
use crate::indian;
use crate::spoken::plain_words;

const ONE: &[&str] = &["it", "this", "that"];
const ALL: &[&str] = &[
    "all",
    "everything",
    "every",
    "them",
    "these",
    "those",
    "both",
];
const AROUND: &[&str] = &[
    "the", "my", "of", "one", "ones", "now", "please", "away", "only", "last",
];

/// What such a sentence is about while the pictures are in front. Without an answer, an AI would look for something to delete in the app
/// behind them. Ask [`read`](super::read) first. Nothing if it names something else.
pub fn deletes_something(text: &str) -> Option<Which> {
    let english = indian::album::in_english(text);
    let words = plain_words(&bare(english.as_deref().unwrap_or(text)));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let rest = match &words[..] {
        [
            "delete" | "remove" | "erase" | "trash" | "discard",
            rest @ ..,
        ] => rest,
        ["get", "rid", "of", rest @ ..] | ["throw", rest @ ..] => rest,
        _ => return None,
    };
    let has = |list: &[&str]| rest.iter().any(|word| list.contains(word));
    let is_vague = |word: &&str| {
        [ONE, ALL, AROUND].iter().any(|list| list.contains(word)) || kind(word).is_some()
    };
    if rest.is_empty() || !rest.iter().all(is_vague) {
        return None;
    }
    let found = rest.iter().find_map(|word| kind(word));
    Some(match found {
        Some((kind, _)) => Which::Found(Search {
            kind: Some(kind),
            ..Search::default()
        }),
        None if has(ALL) => Which::Shown,
        None => Which::It,
    })
}
