//! Whether the person wants a text that they will use, such as a story in a document, and not only an answer.

use super::Told;
use super::ordered::{About, Request, Verbs};
use crate::indian;

const WRITES: Verbs = Verbs {
    all: "write, rewrite, type, compose, draft, jot down",
    on_buttons: "",
    weak: "",
    about: About::Anything,
    can_wait: true,
};
/// Only with something behind it that is a text. "Make the window smaller" writes nothing.
const MAKES: Verbs = Verbs {
    all: "make, create, generate, prepare, finish, complete, continue, extend, expand, lengthen, shorten, put, add, insert, paste, \
          append",
    ..WRITES
};
const TEXTS: &str = "story stories tale poem essay novel article report letter speech chapter chapters paragraph paragraphs \
                     summary blog text notes minutes agenda invitation";
/// "Make it longer", about the story from before
const HOW: &str = "longer shorter funnier sadder happier scarier simpler friendlier politer";

impl Told {
    /// Nobody knows it of a coding agent, which brings its own texts.
    pub(crate) fn wants_a_text(&self) -> bool {
        let request = self.request();
        let writes = |request: &Request| {
            request.orders(&WRITES)
                || request.orders(&MAKES) && (request.has_any(TEXTS) || request.has_any(HOW))
        };
        // The translation counts, and without one the verb in their own language.
        let own = self.words.as_deref().filter(|_| self.english.is_none());
        writes(&request) || own.is_some_and(indian::writing::orders_a_text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wants(words: &str) -> bool {
        let told = Told {
            words: Some(words.into()),
            ..Told::default()
        };
        told.wants_a_text()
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
            "make it longer",
            "make the story longer",
            "add a chapter about the sea",
            "continue the story",
            "put a summary of this page into my notes",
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
            "send it",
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
        let translated = Told {
            words: Some("ஒரு கதை வேணும்".into()),
            english: Some("Write a story in the document".into()),
            ..Told::default()
        };
        assert!(translated.wants_a_text());
        assert!(!Told::default().wants_a_text());
    }
}
