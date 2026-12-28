//! What a person sees while they still speak. Without knowing the language, the service writes everything in Latin letters until
//! the end. So a second connection hears the same in the language of the sentence before, and only its look is used.

use crate::messages::LANGUAGES;
use openctrl_speech::Heard;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const ENGLISH: &str = "en-IN";
/// After so many English sentences in a row nobody pays for a second connection any more.
const ONLY_ENGLISH: u32 = 10;

/// The language that was spoken last, other than English. All recordings share it.
#[derive(Clone, Default)]
pub struct Before(Arc<Mutex<Past>>);

#[derive(Default)]
struct Past {
    language: Option<String>,
    /// Sentences since then.
    english: u32,
}

impl Before {
    /// With what is known from the last time.
    pub fn new(language: Option<String>) -> Before {
        let before = Before::default();
        if let Some(language) = language {
            before.heard(&language);
        }
        before
    }

    pub fn language(&self) -> Option<String> {
        self.past().language.clone()
    }

    pub(crate) fn heard(&self, language: &str) {
        let mut past = self.past();
        if language == ENGLISH {
            past.english += 1;
            if past.english >= ONLY_ENGLISH {
                past.language = None;
            }
        } else if LANGUAGES.iter().any(|(code, _)| *code == language) {
            *past = Past {
                language: Some(language.into()),
                english: 0,
            };
        }
    }

    fn past(&self) -> MutexGuard<'_, Past> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Passes on what both connections say, as if there were only one.
pub(crate) struct Screen {
    /// Nothing once the recording is over.
    tell: Option<Box<dyn FnMut(Heard) + Send>>,
    /// In any language, but in Latin letters.
    latin: String,
    /// In the language of the sentence before. Nothing if nobody listens for that.
    letters: Option<String>,
    shown: String,
}

impl Screen {
    pub(crate) fn new(tell: impl FnMut(Heard) + Send + 'static, two: bool) -> Screen {
        Screen {
            tell: Some(Box::new(tell)),
            latin: String::new(),
            letters: two.then(String::new),
            shown: String::new(),
        }
    }

    /// From the connection that counts.
    pub(crate) fn hear(&mut self, now: Heard) {
        match now {
            Heard::SoFar(words) => {
                self.latin = words;
                self.show();
            }
            Heard::Ready => self.say(now),
            Heard::Final(_) | Heard::Lost(_) => {
                self.say(now);
                self.tell = None;
            }
        }
    }

    /// From the one that is only for the look.
    pub(crate) fn hear_letters(&mut self, now: Heard) {
        match now {
            Heard::SoFar(words) => self.letters = Some(words),
            Heard::Lost(_) => self.letters = None,
            Heard::Ready | Heard::Final(_) => return,
        }
        self.show();
    }

    fn show(&mut self) {
        let words = match &self.letters {
            Some(letters) if !is_english(&self.latin) => {
                // One word may only be faster. With more it seems to be stuck.
                let waits = letters.is_empty() && self.latin.split_whitespace().count() < 2;
                if waits || !letters.is_empty() {
                    letters
                } else {
                    &self.latin
                }
            }
            _ => &self.latin,
        };
        if !words.is_empty() && *words != self.shown {
            self.shown = words.clone();
            self.say(Heard::SoFar(self.shown.clone()));
        }
    }

    fn say(&mut self, now: Heard) {
        if let Some(tell) = &mut self.tell {
            tell(now);
        }
    }
}

/// Written in Latin letters, Indian languages have none of these. English words such as "open" are in all of them.
fn is_english(latin: &str) -> bool {
    const ONLY_THERE: [&str; 16] = [
        "the", "and", "with", "what", "this", "that", "my", "of", "from", "your", "for", "how",
        "when", "where", "which", "it",
    ];
    latin
        .split(|one: char| !one.is_alphabetic())
        .any(|word| ONLY_THERE.contains(&&*word.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_speech::Lost;
    use std::sync::mpsc::channel;

    enum From {
        Counts(Heard),
        Letters(Heard),
    }
    use From::{Counts, Letters};

    fn so_far(words: &str) -> Heard {
        Heard::SoFar(words.into())
    }

    fn told(all: impl IntoIterator<Item = From>) -> Vec<Heard> {
        let (tell, heard) = channel();
        let send = move |now| tell.send(now).unwrap();
        let mut screen = Screen::new(send, true);
        for one in all {
            match one {
                Counts(now) => screen.hear(now),
                Letters(now) => screen.hear_letters(now),
            }
        }
        heard.try_iter().collect()
    }

    #[test]
    fn latin_letters_do_not_flicker_before_the_right_ones() {
        let all = [
            Counts(Heard::Ready),
            Letters(Heard::Ready),
            Counts(so_far("mappai")),
            Letters(so_far("மேப்பை")),
            Counts(so_far("mappai thira")),
            Letters(so_far("மேப்பை திற")),
        ];
        let expected = [Heard::Ready, so_far("மேப்பை"), so_far("மேப்பை திற")];
        assert_eq!(told(all), expected);
    }

    #[test]
    fn an_english_sentence_stays_english() {
        let all = [
            Counts(so_far("Open")),
            Letters(so_far("ஓப்பன்")),
            Counts(so_far("Open the map")),
            Letters(so_far("ஓப்பன் த மேப்")),
        ];
        assert_eq!(told(all), [so_far("ஓப்பன்"), so_far("Open the map")]);
    }

    #[test]
    fn without_the_second_connection_there_are_still_words() {
        let breaks = [
            Letters(so_far("மேப்")),
            Letters(Heard::Lost(Lost::Offline)),
            Counts(so_far("mappai thira")),
        ];
        assert_eq!(told(breaks), [so_far("மேப்"), so_far("mappai thira")]);
        let hangs = [Counts(so_far("mappai")), Counts(so_far("mappai thira"))];
        assert_eq!(told(hangs), [so_far("mappai thira")]);
    }

    #[test]
    fn nothing_comes_after_the_end() {
        let ends = [
            || Heard::Final("Map-ஐ திற.".into()),
            || Heard::Lost(Lost::Offline),
        ];
        for end in ends {
            let all = [Counts(end()), Letters(so_far("மேப்பை"))];
            assert_eq!(told(all), [end()]);
        }
    }

    #[test]
    fn whoever_speaks_only_english_pays_once() {
        let before = Before::new(Some("ta-IN".into()));
        before.heard("en-IN");
        assert_eq!(before.language().as_deref(), Some("ta-IN"), "they mix");
        before.heard("hi-IN");
        assert_eq!(before.language().as_deref(), Some("hi-IN"));
        (0..ONLY_ENGLISH).for_each(|_| before.heard("en-IN"));
        assert_eq!(before.language(), None);
        for nonsense in ["en-IN", "de-DE", ""] {
            assert_eq!(Before::new(Some(nonsense.into())).language(), None);
        }
    }
}
