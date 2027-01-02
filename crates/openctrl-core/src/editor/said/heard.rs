//! Words that a model for speech often takes for each other. They are tried only after nobody has understood the sentence as it
//! is, and they count only if all of it makes sense then.

use super::phrase::Sentence;
use super::words::Word;

/// What was heard, and what was said.
pub(crate) type Heard = &'static [(&'static [&'static str], &'static str)];

const HEARD: Heard = &[
    (&["aero"], "arrow"),
    (&["aerow"], "arrow"),
    (&["arow"], "arrow"),
    (&["error"], "arrow"),
    (&["narrow"], "arrow"),
    (&["a", "row"], "arrow"),
    (&["cycle"], "circle"),
    (&["babble"], "bubble"),
    (&["under", "line"], "underline"),
    (&["high", "light"], "highlight"),
    (&["hi", "light"], "highlight"),
    (&["text", "bubble"], "bubble"),
    (&["blurr"], "blur"),
    (&["erased"], "erase"),
    (&["cropped"], "crop"),
    (&["undue"], "undo"),
    (&["on", "do"], "undo"),
    (&["re", "do"], "redo"),
    (&["coppy"], "copy"),
];
/// Only where an order begins: "high the mail address".
const VERBS: &[(&str, &str)] = &[("high", "hide"), ("hyde", "hide"), ("rite", "write")];

/// "High contrast" is no order, but nobody says "high the contrast".
const OBJECTS: [&str; 8] = [
    "the",
    "my",
    "all",
    "every",
    "this",
    "that",
    "it",
    "everything",
];

/// The sentence as it was probably said. Nothing if no such word is in it.
pub(super) fn otherwise<'a>(sentence: &Sentence<'a>) -> Option<Sentence<'a>> {
    with_others(sentence, HEARD)
}

/// The same with other words. The place in the text stays, so a name is never changed by this.
pub(crate) fn with_others<'a>(sentence: &Sentence<'a>, known: Heard) -> Option<Sentence<'a>> {
    let mut words: Vec<Word> = Vec::new();
    let mut at = 0;
    while let Some(word) = sentence.words.get(at) {
        let rest = &sentence.words[at..];
        let is_it = |(heard, _): &&(&[&str], &str)| {
            let mut both = heard.iter().zip(rest);
            heard.len() <= rest.len() && both.all(|(heard, word)| *heard == word.plain)
        };
        let has_object = rest
            .get(1)
            .is_some_and(|next| OBJECTS.contains(&next.plain.as_str()));
        let verb = VERBS
            .iter()
            .find(|(heard, _)| at == 0 && has_object && *heard == word.plain);
        let (length, plain) = match known.iter().find(is_it) {
            Some((heard, said)) => (heard.len(), *said),
            None => (1, verb.map_or(word.plain.as_str(), |(_, said)| said)),
        };
        let last = &rest[length - 1];
        words.push(Word {
            plain: plain.into(),
            place: word.place.start..last.place.end,
            mark: last.mark,
        });
        at += length;
    }
    // One word alone is too little to say that another one was meant.
    let is_changed = words.len() != sentence.words.len()
        || words
            .iter()
            .zip(&sentence.words)
            .any(|(a, b)| a.plain != b.plain);
    (is_changed && sentence.words.len() > 1).then(|| Sentence::of(words, sentence))
}
