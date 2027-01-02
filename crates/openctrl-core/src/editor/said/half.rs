//! Sentences that only a person understands who heard the one before: "no, the other one", and "make it", which stops in the middle. An
//! AI would have to guess as well, and that costs something.

use crate::spoken::plain_words;

/// The one that somebody chose was wrong: "no, the other one", "I meant the other one", "no, not that one".
pub fn wants_the_other(text: &str) -> bool {
    const BEFORE: [&str; 19] = [
        "no", "nope", "sorry", "wait", "oh", "actually", "not", "this", "that", "one", "i", "mean",
        "meant", "want", "take", "use", "choose", "please", "rather",
    ];
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let from = words.iter().position(|word| !BEFORE.contains(word));
    match from.map(|from| &words[from..]) {
        Some(["the", "other"] | ["the", "other", "one"] | ["other", "one"]) => true,
        Some(_) => false,
        None => words.contains(&"not") && words.ends_with(&["one"]),
    }
}

/// What is missing in a sentence that stops in the middle, for the person. Nothing if it is a whole one, or none at all. What they say
/// next may be the rest of it.
pub fn misses(text: &str) -> Option<&'static str> {
    const ARTICLES: [&str; 5] = ["a", "an", "the", "another", "one"];
    const WHERE: [&str; 7] = ["to", "on", "onto", "next", "into", "at", "in"];
    let words = plain_words(text);
    let mut words: Vec<_> = words.iter().map(String::as_str).collect();
    words.retain(|word| *word != "please");
    while words.len() > 1 && words.last().is_some_and(|it| ARTICLES.contains(it)) {
        words.pop();
    }
    let has_place = words.len() > 1 && words.last().is_some_and(|it| WHERE.contains(it));
    if has_place {
        words.pop();
    }
    Some(match words[..] {
        ["put" | "place" | "draw"] => {
            "Put what, and where? Say for example “put an arrow on Save”."
        }
        ["put" | "place" | "move", "it" | "this" | "that" | "them"] => {
            "Where should it go? Say for example “move it to the top right corner”."
        }
        [
            "make" | "turn" | "color" | "paint",
            "it" | "this" | "that" | "them",
        ] if !has_place => "Make it how? Say for example “make it red”.",
        [
            "hide" | "highlight" | "underline" | "blur" | "circle" | "erase" | "pixelate"
            | "magnify",
        ] => "Which part of the picture? Say its name, such as “the price”.",
        ["write" | "type"] => "Write what? Say for example “write Click here next to Save”.",
        ["crop"] | ["crop", "it"] => "To what? Say for example “crop it to the price”.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Said;
    use crate::editor::said::{Seen, understand};

    #[test]
    fn the_other_one_is_no_question_for_an_ai() {
        for text in [
            "No, the other one.",
            "the other one",
            "I meant the other one",
            "no, not this one, the other one please",
            "No, not that one.",
            "other one",
        ] {
            let text = text.trim_end_matches(" please");
            assert!(wants_the_other(text), "{text}");
        }
        for text in [
            "no",
            "hide the other one",
            "the other arrow",
            "make the other one red",
            "that one",
            "not now",
            "",
        ] {
            assert!(!wants_the_other(text), "{text}");
        }
    }

    #[test]
    fn a_sentence_that_stops_in_the_middle_says_what_is_missing() {
        for (text, asks) in [
            ("put a", "where"),
            ("Draw an...", "where"),
            ("make it", "how"),
            ("make it a", "how"),
            ("move it", "Where"),
            ("move it to the", "Where"),
            ("put it on", "Where"),
            ("hide the", "Which part"),
            ("write", "Write what"),
            ("crop it to", "To what"),
        ] {
            let why = misses(text).unwrap_or_else(|| panic!("{text}"));
            assert!(why.contains(asks), "{text}: {why}");
            assert_eq!(understand(text, &Seen::default()), Said::ForTheAi, "{text}");
        }
        for text in [
            "make it red",
            "put an arrow on Save",
            "make the",
            "add a",
            "copy it",
            "",
            "the",
        ] {
            assert_eq!(misses(text), None, "{text}");
        }
    }
}
