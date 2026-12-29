//! One recording often goes out twice. Without knowing the language, the service writes everything in Latin letters until the end,
//! and short sentences for good. So a second connection hears the same in the language of the sentence before, for the person's
//! own words. The first one finds out the language, and for commands it says what the words mean in English.

use crate::messages::LANGUAGES;
use openctrl_speech::{Heard, Lost};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub(crate) const ENGLISH: &str = "en-IN";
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
    /// The last sentence was heard only once, and it may have been in another language.
    in_doubt: bool,
}

impl Before {
    /// With the [code](Before::code) from the last time.
    pub fn new(code: Option<String>) -> Before {
        let before = Before::default();
        match code {
            Some(code) if code == ENGLISH => before.past().english = ONLY_ENGLISH,
            Some(code) => before.heard(&code),
            None => {}
        }
        before
    }

    pub fn language(&self) -> Option<String> {
        self.past().language.clone()
    }

    pub fn only_english(&self) -> bool {
        self.past().english >= ONLY_ENGLISH
    }

    /// For the next start. Nothing as long as nobody knows.
    pub fn code(&self) -> Option<String> {
        let english = self.only_english().then(|| ENGLISH.into());
        self.language().or(english)
    }

    fn heard(&self, language: &str) {
        let mut past = self.past();
        if language == ENGLISH {
            past.english = past.english.saturating_add(1);
            if past.english >= ONLY_ENGLISH {
                past.language = None;
            }
        } else if LANGUAGES.iter().any(|(code, _)| *code == language) {
            *past = Past {
                language: Some(language.into()),
                ..Past::default()
            };
        }
    }

    /// Something else than English, but nobody knows what.
    fn heard_another(&self) {
        self.past().english = 0;
    }

    /// The last sentence was no command here. If it was heard only once, it may have been in another language, so the next one is
    /// heard twice again. If that is English, nobody pays twice any more.
    pub fn not_understood(&self) {
        let mut past = self.past();
        if std::mem::take(&mut past.in_doubt) && past.english >= ONLY_ENGLISH {
            past.english = ONLY_ENGLISH - 1;
        }
    }

    fn past(&self) -> MutexGuard<'_, Past> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What one connection says.
pub(crate) enum Now {
    Ready,
    SoFar(String),
    /// The last message, as the next one.
    Over(Sentence),
    Lost(Lost),
}

#[derive(Clone, Default)]
pub(crate) struct Sentence {
    pub words: String,
    /// As a code, if the service noticed it by itself and is sure enough.
    pub language: Option<String>,
}

/// How the second connection listens.
pub(crate) struct Own {
    /// Without it the service notices by itself which one it is.
    pub language: Option<String>,
    /// The first connection writes English, whatever is spoken.
    pub translated: bool,
}

type End = Result<Sentence, Lost>;

/// What came of both.
#[derive(Default)]
struct All {
    words: String,
    /// What they mean in English, if they are in another language.
    english: Option<String>,
    /// If the words are only a translation, the language that was spoken.
    translated_from: Option<String>,
}

/// Passes on what both connections say, as if there were only one.
pub(crate) struct Both {
    /// Nothing once the recording is over.
    tell: Option<Box<dyn FnMut(Heard) + Send>>,
    /// Changes only if nobody chose a language.
    before: Option<Before>,
    own: Option<Own>,
    ready: bool,
    /// So far, from the first one. In any language, but in Latin letters.
    latin: String,
    /// So far, from the second one. Nothing if it is lost.
    letters: Option<String>,
    shown: String,
    first_end: Option<End>,
    own_end: Option<End>,
}

impl Both {
    pub(crate) fn new(
        tell: impl FnMut(Heard) + Send + 'static,
        before: Option<Before>,
        own: Option<Own>,
    ) -> Both {
        Both {
            tell: Some(Box::new(tell)),
            before,
            ready: false,
            latin: String::new(),
            letters: own.is_some().then(String::new),
            own,
            shown: String::new(),
            first_end: None,
            own_end: None,
        }
    }

    pub(crate) fn first_says(&mut self, now: Now) {
        match now {
            Now::Ready => return self.is_ready(),
            Now::SoFar(words) => self.latin = words,
            Now::Over(sentence) => self.first_end = Some(Ok(sentence)),
            Now::Lost(why) => self.first_end = Some(Err(why)),
        }
        self.go_on();
    }

    pub(crate) fn own_says(&mut self, now: Now) {
        match now {
            Now::Ready => return self.is_ready(),
            Now::SoFar(words) => self.letters = Some(words),
            Now::Over(sentence) => self.own_end = Some(Ok(sentence)),
            Now::Lost(why) => {
                self.letters = None;
                self.own_end = Some(Err(why));
            }
        }
        self.go_on();
    }

    /// The one that is slower gets everything a little later.
    fn is_ready(&mut self) {
        if !std::mem::replace(&mut self.ready, true) {
            self.say(Heard::Ready);
        }
    }

    fn go_on(&mut self) {
        if self.first_end.is_none() {
            return self.show();
        }
        if self.own.is_some() && self.own_end.is_none() {
            return;
        }
        let end = self.end();
        match end {
            Ok(all) => {
                if let Some(english) = all.english {
                    self.say(Heard::English(english));
                }
                if let Some(language) = all.translated_from {
                    self.say(Heard::Translated(language));
                }
                self.say(Heard::Final(all.words));
            }
            Err(why) => self.say(Heard::Lost(why)),
        }
        self.tell = None;
    }

    fn end(&mut self) -> Result<All, Lost> {
        let first = self.first_end.take().unwrap_or(Err(Lost::Crashed));
        let own = self.own_end.take().and_then(Result::ok);
        let own = own.filter(|own| !own.words.is_empty());
        if let Some(before) = &self.before {
            let sentence = first.as_ref().ok();
            if let Some(sure) = sentence.and_then(|it| it.language.as_ref()) {
                before.heard(sure);
            }
            let in_doubt = |it: &Sentence| {
                it.language.is_none() && !it.words.is_empty() && !is_english(&it.words)
            };
            before.past().in_doubt = self.own.is_none() && sentence.is_some_and(in_doubt);
        }
        let how = self.own.take().unwrap_or(Own {
            language: None,
            translated: false,
        });
        let (first, own) = match (first, own) {
            (Ok(first), Some(own)) if !first.words.is_empty() => (first, own.words),
            (Err(why), None) => return Err(why),
            // One of them is better than nothing.
            (Ok(first), None) => return Ok(self.alone(first, &how)),
            (_, Some(Sentence { words, .. })) => {
                return Ok(All {
                    words,
                    ..All::default()
                });
            }
        };
        let sure = first.language.as_deref();
        let is_english = match sure {
            Some(sure) => sure == ENGLISH,
            None if how.translated => means_the_same(&own, &first.words) || is_english(&own),
            None => false,
        };
        if let (Some(before), None, true) = (&self.before, sure, how.translated) {
            if is_english {
                before.heard(ENGLISH);
            } else {
                before.heard_another();
            }
        }
        // It listened for another language than this one, and writes nonsense then.
        let wrong = sure.is_some() && how.language.is_some() && sure != how.language.as_deref();
        if wrong || !how.translated && sure.is_some() {
            return Ok(self.alone(first, &how));
        }
        Ok(All {
            words: own,
            english: (how.translated && !is_english).then_some(first.words),
            translated_from: None,
        })
    }

    /// If the first connection translated, nobody has the words of the person then.
    fn alone(&self, first: Sentence, how: &Own) -> All {
        let Sentence { words, language } = first;
        let is_english = match &language {
            Some(sure) => sure == ENGLISH,
            // It writes the words so far as they were spoken.
            None => begins_with(&words, &self.latin) || is_english(&self.latin),
        };
        // Without `before`, the person chose the language.
        let chosen = how.language.as_ref().filter(|_| self.before.is_none());
        let from = || {
            let spoken = language.as_ref().or(chosen);
            let mut known = LANGUAGES.iter();
            let name = known.find(|(code, _)| spoken.is_some_and(|it| it == code));
            name.map_or("another language", |(_, name)| name).into()
        };
        All {
            translated_from: (how.translated && !words.is_empty() && !is_english).then(from),
            words,
            english: None,
        }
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

fn words(text: &str) -> impl Iterator<Item = String> {
    let words = text.split(|one: char| !one.is_alphanumeric());
    words.filter(|word| !word.is_empty()).map(str::to_lowercase)
}

fn means_the_same(one: &str, other: &str) -> bool {
    words(one).eq(words(other))
}

fn begins_with(text: &str, begin: &str) -> bool {
    let mut text = words(text);
    let mut begin = words(begin).peekable();
    begin.peek().is_some() && begin.all(|word| text.next() == Some(word))
}

/// Written in Latin letters, Indian languages have none of these. English words such as "open" are in all of them.
fn is_english(text: &str) -> bool {
    const ONLY_THERE: [&str; 16] = [
        "the", "and", "with", "what", "this", "that", "my", "of", "from", "your", "for", "how",
        "when", "where", "which", "it",
    ];
    let is_latin = !text
        .chars()
        .any(|one| one.is_alphabetic() && !one.is_ascii());
    is_latin && words(text).any(|word| ONLY_THERE.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    enum From {
        First(Now),
        Second(Now),
    }
    use From::{First, Second};

    fn so_far(words: &str) -> Now {
        Now::SoFar(words.into())
    }

    fn over(words: &str, language: &str) -> Now {
        Now::Over(Sentence {
            words: words.into(),
            language: (!language.is_empty()).then(|| language.into()),
        })
    }

    fn shows(words: &str) -> Heard {
        Heard::SoFar(words.into())
    }

    fn translated(from: &str) -> Heard {
        Heard::Translated(from.into())
    }

    fn told(own: Option<Own>, before: &Before, all: impl IntoIterator<Item = From>) -> Vec<Heard> {
        let (tell, heard) = channel();
        let send = move |now| tell.send(now).unwrap();
        let mut both = Both::new(send, Some(before.clone()), own);
        for one in all {
            match one {
                First(now) => both.first_says(now),
                Second(now) => both.own_says(now),
            }
        }
        heard.try_iter().collect()
    }

    fn command(language: &str) -> Option<Own> {
        Some(Own {
            language: (!language.is_empty()).then(|| language.into()),
            translated: true,
        })
    }

    fn dictation(language: &str) -> Option<Own> {
        Some(Own {
            translated: false,
            ..command(language).unwrap()
        })
    }

    fn live(all: impl IntoIterator<Item = From>) -> Vec<Heard> {
        told(command("ta-IN"), &Before::default(), all)
    }

    #[test]
    fn latin_letters_do_not_flicker_before_the_right_ones() {
        let all = [
            First(Now::Ready),
            Second(Now::Ready),
            First(so_far("mappai")),
            Second(so_far("மேப்பை")),
            First(so_far("mappai thira")),
            Second(so_far("மேப்பை திற")),
        ];
        let expected = [Heard::Ready, shows("மேப்பை"), shows("மேப்பை திற")];
        assert_eq!(live(all), expected);
    }

    /// Nobody knows which connection is faster.
    #[test]
    fn it_is_ready_once_and_before_the_first_word() {
        let all = [
            Second(Now::Ready),
            Second(so_far("மேப்பை")),
            First(Now::Ready),
            First(so_far("mappai")),
        ];
        assert_eq!(live(all), [Heard::Ready, shows("மேப்பை")]);
    }

    #[test]
    fn an_english_sentence_stays_english() {
        let all = [
            First(so_far("Open")),
            Second(so_far("ஓப்பன்")),
            First(so_far("Open the map")),
            Second(so_far("ஓப்பன் த மேப்")),
        ];
        assert_eq!(live(all), [shows("ஓப்பன்"), shows("Open the map")]);
    }

    #[test]
    fn without_the_second_connection_there_are_still_words() {
        let breaks = [
            Second(so_far("மேப்")),
            Second(Now::Lost(Lost::Offline)),
            First(so_far("mappai thira")),
            First(over("Open the map.", "")),
        ];
        let expected = [
            shows("மேப்"),
            shows("mappai thira"),
            translated("another language"),
            Heard::Final("Open the map.".into()),
        ];
        assert_eq!(live(breaks), expected);
        let hangs = [First(so_far("mappai")), First(so_far("mappai thira"))];
        assert_eq!(live(hangs), [shows("mappai thira")]);
    }

    #[test]
    fn nothing_comes_after_the_end() {
        let lost = || Now::Lost(Lost::Offline);
        let all = [Second(lost()), First(lost()), First(so_far("Map"))];
        assert_eq!(live(all), [Heard::Lost(Lost::Offline)]);
        let all = [Second(over("Map-ஐ திற.", "")), First(lost()), First(lost())];
        assert_eq!(live(all), [Heard::Final("Map-ஐ திற.".into())]);
    }

    /// What is told at the end, in both orders: the words, and what they mean in English.
    fn ends(own: fn() -> Option<Own>, first: (&str, &str), second: &str) -> (String, String) {
        let end = |swapped: bool| {
            let mut all = vec![First(over(first.0, first.1)), Second(over(second, ""))];
            if swapped {
                all.reverse();
            }
            let mut told = told(own(), &Before::default(), all);
            told.retain(|heard| !matches!(heard, Heard::Translated(_)));
            match &told[..] {
                [Heard::Final(words)] => (words.clone(), String::new()),
                [Heard::English(english), Heard::Final(words)] => (words.clone(), english.clone()),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(end(false), end(true));
        end(false)
    }

    fn pair(words: &str, english: &str) -> (String, String) {
        (words.into(), english.into())
    }

    /// The service is never sure of the language of a short sentence.
    #[test]
    fn a_command_comes_in_the_words_of_the_person_and_in_english() {
        let tamil = || command("ta-IN");
        let anything = || command("");
        assert_eq!(
            ends(tamil, ("Open the map.", ""), "Map-ஐ திற."),
            pair("Map-ஐ திற.", "Open the map.")
        );
        assert_eq!(
            ends(tamil, ("Open the map.", "ta-IN"), "Map-ஐ திற."),
            pair("Map-ஐ திற.", "Open the map.")
        );
        assert_eq!(
            ends(anything, ("Open the map.", ""), "Map kholo."),
            pair("Map kholo.", "Open the map.")
        );
        // Then its own words are nonsense.
        assert_eq!(
            ends(tamil, ("Open the map.", "hi-IN"), "Map திறோ."),
            pair("Open the map.", "")
        );
        assert_eq!(
            ends(tamil, ("Stop.", ""), "Stop."),
            pair("Stop.", ""),
            "English needs no translation"
        );
        assert_eq!(
            ends(tamil, ("What is the time?", ""), "What's the time?"),
            pair("What's the time?", "")
        );
    }

    /// Or a message to somebody else is written in English, though the person spoke Hindi.
    #[test]
    fn it_says_when_only_a_translation_is_left() {
        let tell = "Write to Sam that I will come tomorrow.";
        let is_final = |words: &str| Heard::Final(words.into());
        let lost = || Second(Now::Lost(Lost::Offline));
        let hindi = [First(over(tell, "hi-IN")), Second(over("சாம் கோ லிகோ", ""))];
        assert_eq!(live(hindi), [translated("Hindi"), is_final(tell)]);
        let tamil = [First(over(tell, "ta-IN")), lost()];
        assert_eq!(live(tamil), [translated("Tamil"), is_final(tell)]);
        let silent = [First(over(tell, "ta-IN")), Second(over("", ""))];
        assert_eq!(live(silent), [translated("Tamil"), is_final(tell)]);
        // Of a short sentence the service never says the language. Its Latin letters show whether it was English.
        let short = |so_far_heard: &str| {
            let all = [
                First(so_far(so_far_heard)),
                lost(),
                First(over("Type hello.", "")),
            ];
            live(all).contains(&translated("another language"))
        };
        assert!(short("vanakkam type pannu"));
        assert!(!short("Type hello"));
        assert!(!short("type"), "the rest came with the end");

        let (send, heard) = channel();
        let mut chosen = Both::new(move |now| send.send(now).unwrap(), None, command("ta-IN"));
        chosen.own_says(Now::Lost(Lost::Offline));
        chosen.first_says(over(tell, ""));
        let heard: Vec<_> = heard.try_iter().collect();
        assert_eq!(heard, [translated("Tamil"), is_final(tell)]);

        let english = [First(over(tell, "en-IN")), Second(over("ரைட் டு சாம்", ""))];
        assert_eq!(live(english), [is_final(tell)]);
        // Then the first connection writes what was spoken.
        let all = [First(over("कल मिलते हैं।", "hi-IN")), lost()];
        let dictated = told(dictation("ta-IN"), &Before::default(), all);
        assert_eq!(dictated, [is_final("कल मिलते हैं।")]);
    }

    #[test]
    fn a_text_is_written_in_the_letters_of_its_language() {
        let tamil = || dictation("ta-IN");
        assert_eq!(
            ends(tamil, ("Nandri.", ""), "நன்றி."),
            pair("நன்றி.", ""),
            "too short to be sure"
        );
        assert_eq!(
            ends(tamil, ("कल मिलते हैं।", "hi-IN"), "கல் மில்தே"),
            pair("कल मिलते हैं।", "")
        );
        assert_eq!(ends(tamil, ("Nandri.", ""), ""), pair("Nandri.", ""));
    }

    #[test]
    fn whoever_speaks_only_english_pays_once() {
        let before = Before::new(Some("ta-IN".into()));
        before.heard("en-IN");
        assert_eq!(before.language().as_deref(), Some("ta-IN"), "they mix");
        before.heard("hi-IN");
        assert_eq!(before.code().as_deref(), Some("hi-IN"));
        (0..ONLY_ENGLISH).for_each(|_| before.heard("en-IN"));
        assert_eq!(before.language(), None);
        assert!(before.only_english());
        let next_start = Before::new(before.code());
        assert!(next_start.only_english());
        next_start.heard("ta-IN");
        assert!(!next_start.only_english());
        for nonsense in ["de-DE", ""] {
            assert_eq!(Before::new(Some(nonsense.into())).code(), None);
        }
    }

    /// Of short sentences the service never says which language they are in.
    #[test]
    fn short_sentences_show_who_speaks_only_english_too() {
        let before = Before::default();
        let say = |first: &str, second: &str| {
            let all = [First(over(first, "")), Second(over(second, ""))];
            told(command(""), &before, all);
        };
        (1..ONLY_ENGLISH).for_each(|_| say("Scroll down.", "Scroll down."));
        say("Open the map.", "Map kholo.");
        say("Scroll down.", "Scroll down");
        assert!(!before.only_english(), "that was no English");
        (1..ONLY_ENGLISH).for_each(|_| say("Mute.", "Mute."));
        assert!(before.only_english());
    }

    /// One connection alone writes short sentences in Latin letters and never says in which language they are.
    #[test]
    fn words_that_nobody_understood_are_heard_twice_the_next_time() {
        let before = Before::default();
        let twice = |first: &str, second: &str| {
            let all = [First(over(first, "")), Second(over(second, ""))];
            told(command(""), &before, all);
        };
        let once = |words: &str, language: &str| {
            told(None, &before, [First(over(words, language))]);
            before.not_understood();
        };
        (0..ONLY_ENGLISH).for_each(|_| twice("Scroll down.", "Scroll down."));
        before.not_understood();
        assert!(before.only_english(), "both heard the same");
        once("keezhe scroll pannu", "");
        assert!(!before.only_english(), "that may be another language");
        // It was only something for the AI. One more English sentence, and nobody pays twice.
        twice("Mute.", "Mute.");
        assert!(before.only_english());
        for (words, language) in [
            ("What is this page about?", ""),
            ("Summarize", "en-IN"),
            ("", ""),
        ] {
            once(words, language);
            assert!(before.only_english(), "{words:?} is English or nothing");
        }
        once("keezhe scroll pannu", "");
        twice("Scroll down.", "keezhe scroll pannu");
        assert!(!before.only_english());
        twice("Mute.", "Mute.");
        assert!(!before.only_english(), "now it is certain");
    }

    /// The command that nobody understood was typed.
    #[test]
    fn only_the_last_sentence_can_have_been_another_language() {
        let before = Before::new(Some(ENGLISH.into()));
        before.not_understood();
        assert!(before.only_english(), "nobody has spoken");
        told(None, &before, [First(over("keezhe scroll pannu", ""))]);
        told(None, &before, [First(over("What is this?", ""))]);
        before.not_understood();
        assert!(before.only_english());
        told(None, &before, [First(over("keezhe scroll pannu", ""))]);
        told(None, &before, [First(Now::Lost(Lost::Offline))]);
        before.not_understood();
        assert!(before.only_english());
    }
}
