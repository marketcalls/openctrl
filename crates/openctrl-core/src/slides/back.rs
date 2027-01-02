//! "Take that back" and "I want it back after all", right after openctrl has made or changed a presentation. Whoever asks these two first
//! makes sure of that, because at any other time the same words can be about anything.
//!
//! A sentence counts only if all of its words belong to it. "Undo the change on slide 3" and "take Mara back home" are for the AI.

use crate::Wish;
use crate::indian::slides as indian;
use crate::spoken::plain_words;

/// These say nothing about what is meant.
const SAYS_NOTHING: &[&str] = &[
    "a", "actually", "ah", "and", "can", "could", "hey", "hm", "hmm", "just", "lets", "no", "now",
    "oh", "ok", "okay", "oops", "please", "so", "sorry", "the", "to", "uh", "um", "wait", "well",
    "will", "would", "yes", "you",
];
/// At the beginning. "What was the last change" and "did you change it back" want an answer.
const ASKS: &[&str] = &["did", "have", "how", "is", "was", "were", "what", "why"];
/// What was done, and what else stands around the verb.
const ABOUT_IT: &[&str] = &[
    "all",
    "an",
    "as",
    "change",
    "changes",
    "deck",
    "did",
    "edit",
    "edits",
    "everything",
    "file",
    "for",
    "from",
    "have",
    "how",
    "i",
    "id",
    "in",
    "is",
    "it",
    "just",
    "last",
    "latest",
    "like",
    "made",
    "my",
    "new",
    "newest",
    "of",
    "one",
    "ones",
    "ppt",
    "pptx",
    "presentation",
    "presentations",
    "recent",
    "slides",
    "step",
    "that",
    "them",
    "these",
    "thing",
    "this",
    "those",
    "want",
    "was",
    "way",
    "were",
    "what",
    "whole",
    "your",
];
/// The one before the change. "Last" and "previous" alone can be the slide before this one.
const OLD: &[&str] = &[
    "before", "earlier", "old", "older", "original", "was", "were",
];
const PREVIOUS: &[&str] = &["last", "previous"];
const VERSIONS: &[&str] = &["deck", "file", "ppt", "presentation", "slides", "version"];
const IT: &[&str] = &["everything", "it", "that", "them", "this"];
const BRINGS: &[&str] = &["bring", "get", "give", "want"];
const PUTS: &[&str] = &["put", "set", "switch", "turn"];
const GOES: &[&str] = &["go", "make", "return", "restore", "use"];

/// Whether they want it as it was before: "revert that", "take the last change back", "इसे वापस लो", "அதை திரும்ப எடு".
pub fn goes_back(wish: &Wish) -> bool {
    surely_goes_back(wish) || in_english(wish, says_back) || indian::goes_back(&wish.words)
}

/// The same, only in words that cannot mean "put it back where it was": "take that back", "इसे वापस लो", "அதை திரும்ப எடு".
pub fn surely_goes_back(wish: &Wish) -> bool {
    in_english(wish, says_sure_back) || indian::surely_goes_back(&wish.words)
}

/// Whether they want after all what was just taken back: "I want it back", "इसे वापस लाओ", "திரும்ப கொண்டு வா".
pub fn comes_back(wish: &Wish) -> bool {
    in_english(wish, says_again) || indian::comes_back(&wish.words)
}

fn in_english(wish: &Wish, says: impl Fn(&[&str]) -> bool) -> bool {
    [wish.in_english(), &wish.words].into_iter().any(|text| {
        let words = plain_words(text);
        let words = words.iter().map(String::as_str);
        let words: Vec<_> = words.filter(|it| !SAYS_NOTHING.contains(it)).collect();
        let asks = words.first().is_none_or(|first| ASKS.contains(first));
        !asks && says(&words)
    })
}

/// Whether all words are in one of these lists.
fn only(words: &[&str], lists: &[&[&str]]) -> bool {
    let is_known = |word: &&str| lists.iter().any(|list| list.contains(word));
    words.iter().all(is_known)
}

fn says_sure_back(words: &[&str]) -> bool {
    const UNDO: &[&str] = &["reverse", "revert", "roll", "rollback", "undo"];
    const TAKE: &[&str] = &["take", "back"];
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let undoes = words.iter().filter(|word| UNDO.contains(word)).count() == 1
        // Alone, each of them is a key or a word of an app.
        && words.len() > 1
        && only(words, &[UNDO, ABOUT_IT, PREVIOUS, VERSIONS, &["back"]]);
    let is_taken = has(&["take"]) && has(&["back"]) && only(words, &[TAKE, ABOUT_IT, PREVIOUS]);
    undoes || is_taken
}

fn says_back(words: &[&str]) -> bool {
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let changes_it = |two: &[&str]| two[0] == "change" && IT.contains(&two[1]);
    let puts = has(PUTS) || words.windows(2).any(changes_it);
    let is_put_back = puts && has(&["back"]) && only(words, &[PUTS, ABOUT_IT, &["back"]]);
    let names_the_old = has(OLD) || has(PREVIOUS) && has(VERSIONS);
    let moves = has(BRINGS) || puts || has(GOES);
    let lists = [
        BRINGS,
        PUTS,
        GOES,
        OLD,
        PREVIOUS,
        VERSIONS,
        ABOUT_IT,
        &["back", "again"],
    ];
    is_put_back || moves && names_the_old && only(words, &lists)
}

fn says_again(words: &[&str]) -> bool {
    const BACK: &[&str] = &["back", "after", "me", "again"];
    const AGAIN: &[&str] = &["do", "make", "after", "again"];
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let undoes_the_undo = words.iter().filter(|word| **word == "undo").count() == 2
        && only(words, &[&["undo"], ABOUT_IT]);
    let redoes = has(&["redo"]) && words.len() > 1 && only(words, &[&["redo"], ABOUT_IT]);
    let restores = has(&["restore", "undelete"])
        && !has(OLD)
        && words.len() > 1
        && only(words, &[&["restore", "undelete"], ABOUT_IT, BACK]);
    let brings = (has(BRINGS) || has(PUTS) || has(&["take"]))
        && has(&["back"])
        && !has(OLD)
        // "Take me back" is about a page.
        && (!has(&["me"]) || has(&["give"]))
        && only(words, &[BRINGS, PUTS, &["take"], ABOUT_IT, BACK]);
    let does_again = has(&["do", "make"])
        && (has(&["again"]) || has(&["after"]) && has(&["all"]))
        && has(&["it", "that", "this", "them", "presentation"])
        && only(words, &[AGAIN, ABOUT_IT]);
    undoes_the_undo || redoes || restores || brings || does_again
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{editor, film};

    fn said(words: &str, english: Option<&str>) -> Wish {
        Wish::spoken(words, english)
    }

    #[test]
    fn what_was_done_goes_back_in_whatever_words() {
        for words in [
            "undo that",
            "undo it, please",
            "Undo the presentation.",
            "undo the last change",
            "undo your changes",
            "please undo what you just did",
            "take that back",
            "take back the last change",
            "revert that",
            "can you revert the changes",
            "roll it back",
            "put it back",
            "change it back",
            "go back to the old version",
            "go back to the previous version",
            "I want the old one back",
            "make it like it was before",
            "restore the original",
            "undo karo",
            "undo kar do",
            "अनडू करो",
            "इसे अनडू कर दो",
            "इसे वापस लो",
            "यह बदलाव वापस ले लो",
            "पिछला बदलाव वापस लो",
            "पहले जैसा कर दो",
            "पुराना वाला वापस लाओ",
            "undo பண்ணு",
            "அதை undo பண்ணிடு",
            "அதை திரும்ப எடு",
            "இதை வாபஸ் எடுங்க",
            "பழையபடி மாத்து",
            "முன்னாடி மாதிரி பண்ணு",
        ] {
            assert!(goes_back(&said(words, None)), "{words}");
        }
        assert!(goes_back(&said("यह हटाओ", Some("Take it back."))));
    }

    #[test]
    fn what_was_taken_back_comes_again_in_whatever_words() {
        for words in [
            "do it again",
            "redo that",
            "bring it back",
            "bring the presentation back",
            "I want it back",
            "get it back please",
            "give me my slides back",
            "put it back",
            "restore the presentation",
            "undo the undo",
            "redo karo",
            "रीडू करो",
            "इसे वापस लाओ",
            "वापस ले आओ",
            "वापस ला दो",
            "मुझे वो वापस चाहिए",
            "दोबारा करो",
            "redo பண்ணு",
            "திரும்ப கொண்டு வா",
            "அதை மறுபடியும் கொண்டு வாங்க",
            "எனக்கு அது திரும்ப வேணும்",
        ] {
            assert!(comes_back(&said(words, None)), "{words}");
        }
    }

    /// The editor, the window for cutting and the library take back what was done there with the same words as the slides.
    #[test]
    fn every_window_takes_back_in_the_same_words() {
        for words in [
            "undo that",
            "take that back",
            "इसे वापस लो",
            "उसे वापस ले लो",
            "वह बदलाव वापस लो",
            "undo कर दो",
            "அதை திரும்ப எடு",
            "இதை வாபஸ் எடுங்க",
            "அதை undo பண்ணு",
        ] {
            let wish = said(words, None);
            assert!(goes_back(&wish), "slides: {words}");
            assert!(surely_goes_back(&wish), "{words}");
            let undo = editor::Said::Orders(vec![editor::Order::Undo(1)]);
            assert_eq!(
                editor::understand(words, &editor::Seen::default()),
                undo,
                "{words}"
            );
            let undo = film::Said::Orders(vec![film::Order::Undo(1)]);
            assert_eq!(
                film::understand(words, &film::Seen::default()),
                undo,
                "{words}"
            );
        }
        // As it was before, or where it was before.
        for words in [
            "put it back",
            "change it back",
            "पहले जैसा कर दो",
            "वापस कर दो",
            "பழையபடி மாத்து",
            "இதை திரும்ப கொண்டு வா",
        ] {
            assert!(!surely_goes_back(&said(words, None)), "{words}");
        }
    }

    #[test]
    fn whatever_speaks_of_something_else_is_not_meant() {
        for words in [
            "undo",
            "Undo.",
            "redo",
            "अनडू",
            "back",
            "go back",
            "go back to the previous slide",
            "go back to the last one",
            "take me back",
            "take Mara back home",
            "undo the change on slide 3",
            "make a presentation about water",
            "make slide 3 shorter",
            "make the title like it was in the mail",
            "bring the window to the front",
            "give Mara the old laptop back",
            "what was the last change",
            "did you change it back",
            "I want a new presentation",
            "वापस जाओ",
            "वापस",
            "मुझे पानी चाहिए",
            "मेल वापस भेजो",
            "पुरानी फाइल खोलो",
            "திரும்ப",
            "திரும்ப போ",
            "போட்டோ எடு",
            "மெயில் திரும்ப அனுப்பு",
        ] {
            assert!(!goes_back(&said(words, None)), "{words}");
            assert!(!comes_back(&said(words, None)), "{words}");
        }
        for words in [
            "undo that",
            "take the old one",
            "पहले जैसा कर दो",
            "इसे वापस लो",
        ] {
            assert!(!comes_back(&said(words, None)), "{words}");
        }
        for words in [
            "bring it back",
            "do it again",
            "इसे वापस लाओ",
            "திரும்ப கொண்டு வா",
        ] {
            assert!(!goes_back(&said(words, None)), "{words}");
        }
    }
}
