//! What an engine has to do, and what openctrl adds around every one of them.

use crate::SAMPLES_A_SECOND;
use crate::language::Language;
use std::path::{Path, PathBuf};

#[cfg(feature = "engine")]
mod sherpa;
mod tiny;

/// Loads what the arguments of the helper name: the folder of the model, and then the files of a small one. Nothing if this
/// build has no engine for it, or if the files are no model.
pub fn load(arguments: &[PathBuf]) -> Option<Box<dyn Engine>> {
    match arguments {
        [folder] => large(folder),
        [_, recognizer, detector] => tiny::load(recognizer, detector),
        _ => None,
    }
}

#[cfg(feature = "engine")]
fn large(folder: &Path) -> Option<Box<dyn Engine>> {
    sherpa::load(folder)
}

#[cfg(not(feature = "engine"))]
fn large(_: &Path) -> Option<Box<dyn Engine>> {
    None
}

/// Turns sound into words.
pub trait Engine {
    /// `names` are what the person may well say, such as the apps that they have. An engine that cannot use them ignores them.
    fn start(&self, language: &Language, names: &[String]) -> Box<dyn Hearing + '_>;
}

/// One recording. Dropping it drops the sound.
pub trait Hearing {
    /// Takes one channel with [`SAMPLES_A_SECOND`], between -1 and 1. Gives all words so far, or nothing if the engine broke.
    fn hear(&mut self, samples: &[f32]) -> Option<String>;
    /// Whether the voice sounds as if the sentence is over, or as if the person goes on. Told once for each pause, and only by
    /// an engine that can hear it.
    fn finished(&mut self) -> Option<bool> {
        None
    }
    /// There is no more sound. Gives the final text.
    fn finish(self: Box<Self>) -> Option<String>;
}

/// Quiet around the recording. Without it, the models get the first and the last word wrong.
const BEFORE: usize = SAMPLES_A_SECOND * 4 / 10;
const AFTER: usize = SAMPLES_A_SECOND;

/// What a sample of 16 bits is divided by to be between -1 and 1.
pub const LOUDEST: f32 = 32_768.0;

/// Listens for one recording. Nobody spoke means an empty text, whatever the engine thinks.
pub struct Ear<'a> {
    hearing: Box<dyn Hearing + 'a>,
    /// There was anything at all. A microphone without permission gives plain silence.
    sound: bool,
    /// All words so far, as the person sees them.
    words: String,
}

impl<'a> Ear<'a> {
    pub fn open(engine: &'a dyn Engine, language: &Language, names: &[String]) -> Option<Ear<'a>> {
        let mut hearing = engine.start(language, names);
        hearing.hear(&[0.0; BEFORE])?;
        Some(Ear {
            hearing,
            sound: false,
            words: String::new(),
        })
    }

    pub fn hear(&mut self, samples: &[i16]) -> Option<String> {
        self.sound |= samples.iter().any(|sample| sample.unsigned_abs() > 1);
        let samples: Vec<f32> = samples
            .iter()
            .map(|one| f32::from(*one) / LOUDEST)
            .collect();
        let text = self.hearing.hear(&samples)?;
        self.words = match self.sound {
            true => one_line(&text),
            false => String::new(),
        };
        Some(self.words.clone())
    }

    /// See [`Hearing::finished`]. Whoever has said nothing has not finished either.
    pub fn finished(&mut self) -> Option<bool> {
        let finished = self.hearing.finished();
        finished.filter(|_| !self.words.is_empty())
    }

    pub fn finish(mut self) -> Option<String> {
        if !self.sound {
            return Some(String::new());
        }
        self.hearing.hear(&[0.0; AFTER])?;
        let text = one_line(&self.hearing.finish()?);
        // An engine may lose short words at the very end. The person has seen them, and let go of the key.
        Some(match text.is_empty() {
            true => self.words,
            false => text,
        })
    }
}

/// One line without spaces around it. Punctuation alone is nothing that a person said.
pub(crate) fn one_line(text: &str) -> String {
    let words = text.split(|letter: char| letter.is_whitespace() || letter.is_control());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    match words
        .iter()
        .any(|word| word.contains(char::is_alphanumeric))
    {
        true => words.join(" "),
        false => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Notes what it hears, and always believes to have heard the same.
    struct Parrot {
        says: &'static str,
        heard: RefCell<Vec<f32>>,
    }

    struct Beak<'a>(&'a Parrot);

    impl Engine for Parrot {
        fn start(&self, _: &Language, _: &[String]) -> Box<dyn Hearing + '_> {
            Box::new(Beak(self))
        }
    }

    impl Hearing for Beak<'_> {
        fn hear(&mut self, samples: &[f32]) -> Option<String> {
            self.0.heard.borrow_mut().extend(samples);
            Some(self.0.says.into())
        }

        fn finish(self: Box<Self>) -> Option<String> {
            Some(self.0.says.into())
        }
    }

    fn after(says: &'static str, sound: &[i16]) -> (String, String, Vec<f32>) {
        let parrot = Parrot {
            says,
            heard: RefCell::default(),
        };
        let english = Language::read("en-US").unwrap();
        let mut ear = Ear::open(&parrot, english, &[]).unwrap();
        let so_far = ear.hear(sound).unwrap();
        let text = ear.finish().unwrap();
        (so_far, text, parrot.heard.take())
    }

    #[test]
    fn silence_is_an_empty_text_even_if_the_engine_believes_to_hear_words() {
        // The second one is what the smallest step of a sound card adds.
        for sound in [&[0; 16_000][..], &[1, -1, 0, 1], &[]] {
            let (so_far, text, _) = after("Thank you.", sound);
            assert_eq!((so_far.as_str(), text.as_str()), ("", ""));
        }
    }

    #[test]
    fn noise_that_the_engine_takes_for_a_full_stop_is_an_empty_text() {
        for says in ["", " ", ".", " . ", "...", "?!", "\n", "। ", "-"] {
            assert_eq!(after(says, &[900, -900]).1, "", "{says:?}");
        }
    }

    /// Says each of them in turn.
    struct Moody(Vec<Option<&'static str>>);

    struct Mood<'a>(std::slice::Iter<'a, Option<&'static str>>);

    impl Engine for Moody {
        fn start(&self, _: &Language, _: &[String]) -> Box<dyn Hearing + '_> {
            Box::new(Mood(self.0.iter()))
        }
    }

    impl Hearing for Mood<'_> {
        fn hear(&mut self, _: &[f32]) -> Option<String> {
            self.0.next()?.map(String::from)
        }

        fn finish(mut self: Box<Self>) -> Option<String> {
            self.hear(&[])
        }
    }

    /// The first and the last but one are for the quiet around the sound.
    fn text_of(says: &[&'static str]) -> String {
        let engine = Moody(says.iter().copied().map(Some).collect());
        let mut ear = Ear::open(&engine, Language::read("en-US").unwrap(), &[]).unwrap();
        for _ in 0..says.len() - 3 {
            ear.hear(&[900, -900]).unwrap();
        }
        ear.finish().unwrap()
    }

    #[test]
    fn words_that_the_person_saw_last_are_not_lost_at_the_end() {
        assert_eq!(text_of(&["", "Go", "Go back.", "Go back.", ""]), "Go back.");
        assert_eq!(text_of(&["", "Go", "Go back.", "", ""]), "Go back.");
        // The engine may still change its mind to other words.
        assert_eq!(text_of(&["", "Go", "Go back.", "Go", "Go bad."]), "Go bad.");
    }

    /// A noise can look like a word for a moment. Whoever saw it vanish does not expect it to be done.
    #[test]
    fn words_that_vanished_while_the_person_still_spoke_stay_away() {
        assert_eq!(text_of(&["", "Yes.", "", "", ""]), "");
    }

    #[test]
    fn a_text_is_one_line_so_it_never_sends_a_message() {
        let says = " Meet me\r\nat ten.\u{2028}\tBring\u{b} 2 \u{2029}bags.\n";
        let (so_far, text, _) = after(says, &[900]);
        assert_eq!(text, "Meet me at ten. Bring 2 bags.");
        assert_eq!(so_far, text);
    }

    #[test]
    fn words_in_every_script_stay_as_they_are() {
        for says in ["नमस्ते, आप कैसे हैं?", "お元気ですか。", "مرحبا", "7"]
        {
            assert_eq!(after(says, &[900]).1, says);
        }
    }

    #[test]
    fn the_sound_gets_quiet_around_it() {
        let (_, _, heard) = after("Hi", &[i16::MIN, 16_384, i16::MAX]);
        assert_eq!(heard.len(), BEFORE + 3 + AFTER);
        assert_eq!(heard[BEFORE..BEFORE + 2], [-1.0, 0.5]);
        assert!(heard[BEFORE + 2] < 1.0);
        assert!(heard[..BEFORE].iter().all(|sample| *sample == 0.0));
        assert!(heard[BEFORE + 3..].iter().all(|sample| *sample == 0.0));
    }

    /// Says the words, and whether that was all.
    struct Listener(&'static str, Option<bool>);

    impl Engine for Listener {
        fn start(&self, _: &Language, _: &[String]) -> Box<dyn Hearing + '_> {
            Box::new(Listener(self.0, self.1))
        }
    }

    impl Hearing for Listener {
        fn hear(&mut self, _: &[f32]) -> Option<String> {
            Some(self.0.into())
        }

        fn finished(&mut self) -> Option<bool> {
            self.1.take()
        }

        fn finish(self: Box<Self>) -> Option<String> {
            Some(self.0.into())
        }
    }

    #[test]
    fn a_pause_counts_once_and_only_after_words() {
        let english = Language::read("en-US").unwrap();
        for (words, sound, expected) in [
            ("Go back.", &[900, -900][..], Some(true)),
            (" . ", &[900, -900], None),
            ("Thank you.", &[0, 1], None),
        ] {
            let engine = Listener(words, Some(true));
            let mut ear = Ear::open(&engine, english, &[]).unwrap();
            ear.hear(sound).unwrap();
            assert_eq!(ear.finished(), expected, "{words}");
            assert_eq!(ear.finished(), None, "{words}");
        }
    }

    #[test]
    fn a_broken_engine_is_not_taken_for_silence() {
        struct Broken;
        impl Engine for Broken {
            fn start(&self, _: &Language, _: &[String]) -> Box<dyn Hearing + '_> {
                Box::new(Broken)
            }
        }
        impl Hearing for Broken {
            fn hear(&mut self, _: &[f32]) -> Option<String> {
                None
            }
            fn finish(self: Box<Self>) -> Option<String> {
                None
            }
        }
        let english = Language::read("en-US").unwrap();
        assert!(Ear::open(&Broken, english, &[]).is_none());
    }
}
