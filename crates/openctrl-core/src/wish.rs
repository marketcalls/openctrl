//! What a person asks for.

use crate::short::{Short, ends_the_work, is_enough, says_again, short};
use crate::spoken::{joined, written};
use std::fmt;

/// The person's own words. If those are in another language, a service for speech may also have said what they mean in English,
/// which everything here understands best. No text that is written or sent for the person comes from that.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Wish {
    pub words: String,
    pub english: Option<String>,
    /// They said it aloud, so some of the words may have been heard wrong.
    pub spoken: bool,
    /// The words are only a translation into English from this language, because the person's own ones got lost.
    pub translated_from: Option<String>,
}

impl Wish {
    /// As a person would have typed what they said.
    pub fn spoken(words: &str, english: Option<&str>) -> Wish {
        Wish {
            words: written(words),
            english: english.map(written),
            spoken: true,
            translated_from: None,
        }
    }

    pub fn translated_from(self, language: Option<String>) -> Wish {
        Wish {
            translated_from: language,
            ..self
        }
    }

    /// With what the person said later about the same thing.
    pub fn add(&mut self, more: &Wish) {
        if self.english.is_some() || more.english.is_some() {
            self.english = Some(joined(self.in_english(), more.in_english()));
        }
        self.words = joined(&self.words, &more.words);
        self.spoken |= more.spoken;
        if self.translated_from.is_none() {
            self.translated_from.clone_from(&more.translated_from);
        }
    }

    pub fn in_english(&self) -> &str {
        self.english.as_deref().unwrap_or(&self.words)
    }

    pub fn is_empty(&self) -> bool {
        self.words.trim().is_empty()
    }

    /// If the person said nothing else than one of these.
    pub fn short(&self) -> Option<Short> {
        let english = self.english.as_deref().and_then(short);
        match short(&self.words) {
            None => english,
            _ if english == Some(Short::Stop) => english, // it is never missed
            own => own,
        }
    }
}

impl Wish {
    /// "None", "not needed" or "just two" as the answer to a question. While a task runs, the same words end it.
    pub fn is_enough(&self) -> bool {
        let stops = self.english.as_deref().and_then(short) == Some(Short::Stop);
        is_enough(&self.words) && !stops
    }

    /// Whether the work that runs now has to end: "stop", and also "quit" and "stop making slides", which mean something else as long as
    /// nothing runs.
    pub fn ends_the_work(&self) -> bool {
        self.short() == Some(Short::Stop)
            || ends_the_work(&self.words)
            || self.english.as_deref().is_some_and(ends_the_work)
    }

    /// "Try again", in any of the languages.
    pub fn says_again(&self) -> bool {
        says_again(&self.words) || self.english.as_deref().is_some_and(says_again)
    }
}

impl<T: Into<String>> From<T> for Wish {
    fn from(words: T) -> Wish {
        Wish {
            words: words.into(),
            english: None,
            spoken: false,
            translated_from: None,
        }
    }
}

/// Never shows the words, so they cannot get into a log this way.
impl fmt::Debug for Wish {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let english = self.english.as_ref().map(String::len);
        write!(
            f,
            "Wish({} bytes, in English {english:?})",
            self.words.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_no_before_a_breath_counts_for_what_comes_after_it() {
        let mut wish = Wish::spoken("Sam को लिखो, but don't", Some("Write to Sam, but don't."));
        wish.add(&Wish::spoken("send करो", Some("Send it.")));
        assert_eq!(wish.words, "Sam को लिखो, but don't send करो");
        assert_eq!(wish.in_english(), "Write to Sam, but don't Send it.");
        wish.add(&"Thanks".into());
        assert_eq!(
            wish.in_english(),
            "Write to Sam, but don't Send it.\nThanks"
        );
    }

    #[test]
    fn stop_counts_in_any_language_that_was_translated() {
        let stops = |words, english| Wish::spoken(words, english).short() == Some(Short::Stop);
        assert!(stops("Stop.", None));
        assert!(stops("ଅଟକାଅ", Some("Stop.")));
        assert!(!stops("ଅଟକାଅ", None), "nobody knows that word here");
        assert!(!stops("Music நிறுத்து", Some("Stop the music.")));
    }

    #[test]
    fn a_spoken_address_is_written_out_in_both() {
        let wish = Wish::spoken("example dot com திற", Some("Open example dot com."));
        assert_eq!(wish.words, "example.com திற");
        assert_eq!(wish.in_english(), "Open example.com.");
    }

    #[test]
    fn later_words_come_after_the_first_ones_in_both_languages() {
        let mut wish = Wish::spoken("இசை போடு", Some("Play music"));
        wish.add(&"but quietly".into());
        assert_eq!(wish.words, "இசை போடு\nbut quietly");
        assert_eq!(wish.in_english(), "Play music\nbut quietly");
        let mut wish = Wish::from("play music");
        wish.add(&"but quietly".into());
        assert_eq!(wish.english, None);
        assert!(!wish.spoken);
        wish.add(&Wish::spoken("very quietly", None));
        assert!(wish.spoken, "a part of it may have been heard wrong");
    }

    #[test]
    fn a_translation_stays_one_with_what_is_said_later() {
        let hindi = || Some("Hindi".to_string());
        let mut wish = Wish::spoken("Write to Sam", None).translated_from(hindi());
        wish.add(&Wish::spoken("कल", None));
        assert_eq!(wish.translated_from, hindi());
        let mut wish = Wish::spoken("Sam को लिखो", None);
        wish.add(&Wish::spoken("tomorrow", None).translated_from(hindi()));
        assert_eq!(wish.translated_from, hindi());
    }

    #[test]
    fn no_log_gets_the_words() {
        let wish = Wish::spoken("ரகசியம்", Some("A secret"));
        let shown = format!("{wish:?}");
        assert!(
            !shown.contains("secret") && !shown.contains("ரகசியம்"),
            "{shown}"
        );
    }
}
