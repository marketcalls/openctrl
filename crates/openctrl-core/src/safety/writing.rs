//! Whether the person wants a text that they will use, such as a story in a document, and not only an answer.

use super::Told;
use super::ordered::{About, Request, Verbs, is_in};
use crate::Wish;
use crate::indian::{self, asks};
use crate::spoken::plain_words;

const WRITES: Verbs = Verbs {
    all: "write, rewrite, type, compose, jot down",
    on_buttons: "",
    weak: "",
    about: About::Anything,
    can_wait: true,
};
const DRAFTS: Verbs = Verbs {
    all: "draft",
    ..WRITES
};
/// Only with something behind it that is a text. "Make the window smaller" writes nothing.
const MAKES: Verbs = Verbs {
    all: "make, create, generate, prepare, finish, complete, continue, extend, expand, lengthen, shorten, put, add, insert, paste, \
          append",
    ..WRITES
};
/// The text has to be there already.
const CHANGES: Verbs = Verbs {
    all: "finish, complete, continue, extend, expand, lengthen, shorten",
    ..WRITES
};
const TEXTS: &str = "story stories tale poem essay novel article report letter speech chapter chapters paragraph paragraphs \
                     summary blog text notes minutes agenda invitation draft";
/// "Make it longer", about the story from before
const HOW: &str = "longer shorter funnier sadder happier scarier simpler friendlier politer";
const STORIES: &str = "story stories tale poem novel essay fable joke lyrics chapter chapters";
/// Such a text says something that is true, also if it is about a story.
const LETTERS: &str =
    "letter mail email message note notes report summary minutes agenda invitation speech";
/// Where a text can stand, behind "in" or "into"
const PLACES: &str = "document doc documents docs note notes notepad file page app editor processor window sheet slide field box \
                      mail email letter message chat reply";

/// The text that somebody ordered in an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    Nothing,
    /// A letter, a report. What is to be in it may be something that only they know.
    Text,
    /// Nobody has to know how it goes on.
    Story,
    /// A presentation, or something else about its slides. Only whoever knows that openctrl writes some there says so.
    Slides,
}

impl Told {
    /// Nobody knows it of a coding agent, which brings its own texts.
    pub(crate) fn wanted(&self) -> Wanted {
        let words = self.in_plain_words();
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        let request = self.request();
        let makes = request.orders(&MAKES) && (request.has_any(TEXTS) || request.has_any(HOW));
        let puts = request.orders(&MAKES) && puts_it_there(&words);
        let is_ordered = (writes(&request, &words) || makes || puts) && !is_only_to_hear(&words);
        let own = || {
            self.untranslated()
                .is_some_and(indian::writing::orders_a_text)
        };
        let has = |list: &str| words.iter().any(|word| is_in(list, word));
        match is_ordered || own() {
            false => Wanted::Nothing,
            true if has(STORIES) && !has(LETTERS) || asks::is_about_a_story(&words) => {
                Wanted::Story
            }
            true => Wanted::Text,
        }
    }

    /// "Make it longer", "continue the story": about a text that is there already, and these words do not say where.
    pub(crate) fn is_about_an_earlier_text(&self) -> bool {
        let words = self.in_plain_words();
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        let request = self.request();
        let changes = request.orders(&MAKES) && request.has_any(HOW) || request.orders(&CHANGES);
        let own = || {
            self.untranslated()
                .is_some_and(indian::writing::changes_a_text)
        };
        (changes || own()) && !writes(&request, &words) && !has_a_place(&words)
    }

    fn in_plain_words(&self) -> Vec<String> {
        let words = self.english.as_ref().or(self.words.as_ref());
        plain_words(words.map_or("", String::as_str))
    }

    /// The translation counts, and without one the verb in their own language.
    fn untranslated(&self) -> Option<&str> {
        self.words.as_deref().filter(|_| self.english.is_none())
    }
}

/// "Draft a mail", but not "delete the draft"
fn writes(request: &Request, words: &[&str]) -> bool {
    const BEFORE_A_THING: &str =
        "the a an my your our his her their this that these those no all every";
    const BETWEEN: &str = "old new first second last latest newest oldest other unsent empty";
    let is_a_verb = |at: usize| {
        let mut before = words[..at].iter().rev();
        let before = before.find(|word| !is_in(BETWEEN, word));
        words[at] == "draft" && !before.is_some_and(|word| is_in(BEFORE_A_THING, word))
    };
    request.orders(&WRITES) || request.orders(&DRAFTS) && (0..words.len()).any(is_a_verb)
}

/// "Tell me a joke": whether somebody wanted to hear a text, in a request that is over.
pub(crate) fn wanted_to_hear_one(wish: &Wish) -> bool {
    let words = plain_words(wish.in_english());
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    (0..words.len()).any(|at| tells(&words[at..])) || indian::writing::tells_a_text(&wish.words)
}

/// "Write a poem and read it to me", "make up a story": whoever wants to hear a text names no place for it. Not if it is to be
/// written after that.
fn is_only_to_hear(words: &[&str]) -> bool {
    const WRITTEN: &str = "write rewrite type compose draft put";
    let heard = (0..words.len()).rev().find(|&at| tells(&words[at..]));
    let is_written = |at: usize| words[at + 1..].iter().any(|word| is_in(WRITTEN, word));
    heard.is_some_and(|at| !is_written(at)) && !has_a_place(words)
}

/// "Tell it to me", "read me the poem", "read it aloud", "make up a story", but not "tell me what is in it"
fn tells(words: &[&str]) -> bool {
    const TELLS: &str = "tell read recite sing narrate";
    const ME: &str = "me us";
    const IT: &str = "it them that this";
    /// Between "me" and the text: "me a very long story"
    const BETWEEN: &str = "a an the this that your my very really long longer short shorter funny sad nice good little whole new \
                           another";
    let [verb, rest @ ..] = words else {
        return false;
    };
    let is_a_text = |words: &[&str]| {
        let text = words.iter().find(|word| !is_in(BETWEEN, word));
        text.is_some_and(|text| is_in(STORIES, text))
            || words.first().is_some_and(|it| is_in(IT, it))
    };
    match rest {
        ["up", ..] => is_in("make making", verb),
        [me, text @ ..] if is_in(TELLS, verb) && is_in(ME, me) => is_a_text(text),
        [it, "to", me, ..] => is_in(TELLS, verb) && is_in(IT, it) && is_in(ME, me),
        [it, how, ..] => is_in(TELLS, verb) && is_in(IT, it) && is_in("aloud out", how),
        _ => false,
    }
}

/// "Put it into the document", "paste that in my note": the text from before. A file goes into a folder.
fn puts_it_there(words: &[&str]) -> bool {
    let puts = |it: &[&str]| {
        is_in("put add insert paste append", it[0])
            && is_in("it that this them", it[1])
            && is_in("in into inside on onto", it[2])
    };
    words.windows(3).any(puts) && has_a_place(words) && !words.contains(&"folder")
}

/// "In the document", "into my notes"
fn has_a_place(words: &[&str]) -> bool {
    /// "In a new empty document"
    const NEAR: usize = 4;
    (0..words.len()).any(|at| {
        let mut next = words[at + 1..].iter().take(NEAR);
        is_in("in into inside on onto", words[at]) && next.any(|word| is_in(PLACES, word))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wants(words: &str) -> bool {
        let told = Told {
            words: Some(words.into()),
            ..Told::default()
        };
        told.wanted() != Wanted::Nothing
    }

    #[test]
    fn whoever_orders_a_text_wants_it_in_an_app() {
        let mut wrong = Vec::new();
        for words in [
            "write a very long story in the document",
            "open the word processor and write a story about a lighthouse",
            "Please write a letter to Kim",
            "can you write a long essay on rain in a new document",
            "I want you to write a story of 5,000 words",
            "type a poem into my note",
            "draft a mail to Sam about the meeting",
            "open the mail and draft an answer",
            "please draft the letter",
            "create a draft about the trip",
            "make it longer",
            "make the story longer",
            "add a chapter about the sea",
            "continue the story",
            "put a summary of this page into my notes",
            "put it into the document",
            "now add that to my notes",
            "create a report about the sales in a new document",
            "एक लंबी कहानी लिखो",
            "दस्तावेज़ में एक कहानी लिख दो",
            "ek lambi kahani likho",
            "ஒரு பெரிய கதை எழுது",
            "ఒక కథ రాయి",
            "একটা গল্প লেখো",
            "એક વાર્તા લખો",
        ] {
            if !wants(words) {
                wrong.push(words);
            }
        }
        assert_eq!(wrong, [""; 0], "no order");
        for words in [
            "tell me a story",
            "what does this mean?",
            "what did I write yesterday?",
            "read what Sam wrote",
            "how do I write a letter?",
            "summarize this page",
            "explain the second paragraph",
            "make the window smaller",
            "put it into the trash",
            "put it into the document folder",
            "send it",
            "delete the draft called Trip",
            "open my last draft",
            "send the old draft to Sam",
            "don't write anything, just tell me a story",
            "is the report ready?",
            "open my notes",
            "एक कहानी सुनाओ",
            "क्या लिखा है?",
            "कुछ मत लिखो",
            "ஒரு கதை சொல்லு",
            "எழுத வேண்டாம்",
        ] {
            if wants(words) {
                wrong.push(words);
            }
        }
        assert_eq!(wrong, [""; 0], "an order");
        for (words, wanted) in [
            ("write a story in the document", Wanted::Story),
            ("एक लंबी कहानी लिखो", Wanted::Story),
            ("ஒரு பெரிய கதை எழுது", Wanted::Story),
            ("write a letter to my landlord", Wanted::Text),
            ("write a mail to Sam about the story", Wanted::Text),
            ("make it longer", Wanted::Text),
        ] {
            let told = Told {
                words: Some(words.into()),
                ..Told::default()
            };
            assert_eq!(told.wanted(), wanted, "{words}");
        }
        let translated = Told {
            words: Some("ஒரு கதை வேணும்".into()),
            english: Some("Write a story in the document".into()),
            ..Told::default()
        };
        assert_eq!(translated.wanted(), Wanted::Story);
        assert_eq!(Told::default().wanted(), Wanted::Nothing);
    }

    /// A word for a long text, or a verb that makes one, does not say that it is to stand anywhere.
    #[test]
    fn whoever_wants_to_hear_a_text_wants_it_in_no_app() {
        let mut wrong = Vec::new();
        for words in [
            "make up a story and tell it to me",
            "make up a story about a cat",
            "write a poem and read it to me",
            "create a story about a cat and read it to me",
            "write me a poem and read it aloud",
            "make a long story and tell me the story",
            "लंबी कहानी सुनाओ",
            "मुझे एक लंबी कहानी सुनाओ",
            "लंबी कहानी सुना दो",
            "एक कहानी लिखो और सुनाओ",
            "ek lambi kahani sunao",
            "எனக்கு நீளமா ஒரு கதை சொல்லு",
            "நீளமா ஒரு கதை சொல்லு",
        ] {
            if wants(words) {
                wrong.push(words);
            }
        }
        assert_eq!(wrong, [""; 0], "an order");
        for words in [
            "write a story in the document and read it to me",
            "write a poem into my notes, then read it aloud",
            "tell me a story, and then write it into the document",
            "read me the poem and write one like it",
            "write to Sam that I am late, and tell me what is in my calendar today",
            "दस्तावेज़ में एक कहानी लिखो और सुनाओ",
            "इसे और लंबा करो",
            "कहानी लंबी कर दो",
            "एक लंबी कहानी बना दो",
            "இதை நீளமா பண்ணு",
        ] {
            if !wants(words) {
                wrong.push(words);
            }
        }
        assert_eq!(wrong, [""; 0], "no order");
    }

    #[test]
    fn a_request_can_be_about_a_text_that_is_there_already() {
        let is_about = |words: &str| {
            let told = Told {
                words: Some(words.into()),
                ..Told::default()
            };
            told.is_about_an_earlier_text()
        };
        for words in [
            "make it longer",
            "make it shorter",
            "make it simpler",
            "can you make the explanation shorter",
            "make the story longer",
            "continue the story",
            "इसे लंबा करो",
            "இதை நீளமா பண்ணு",
        ] {
            assert!(is_about(words), "{words}");
        }
        for words in [
            "write a longer story",
            "make it longer in the document",
            "continue the story in my notes",
            "add a chapter about the sea",
            "create a report about the sales",
            "एक लंबी कहानी लिखो",
            "open my notes",
        ] {
            assert!(!is_about(words), "{words}");
        }
    }
}
