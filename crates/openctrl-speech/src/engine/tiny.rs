//! The engine for the small models. It is in every build. One thread, because more were not needed when it was measured.

use super::{Engine, Hearing};
use crate::language::Language;
use std::path::Path;
use tinyasr::{Event, Models, Options, Session, Word};

struct Tiny(Models);

struct Sound<'a> {
    session: Session<'a>,
    words: Words,
}

/// Nothing if one of the files is missing or no model.
pub fn load(recognizer: &Path, detector: &Path) -> Option<Box<dyn Engine>> {
    let models = Models::load_file(recognizer, detector).ok()?;
    Some(Box::new(Tiny(models)))
}

impl Engine for Tiny {
    fn start(&self, language: &Language) -> Box<dyn Hearing + '_> {
        match Session::new(&self.0, name(language), Options::default()) {
            Ok(session) => Box::new(Sound {
                session,
                words: Words::default(),
            }),
            Err(_) => Box::new(Unknown),
        }
    }
}

impl Hearing for Sound<'_> {
    fn hear(&mut self, samples: &[f32]) -> Option<String> {
        self.words.take(self.session.push(samples));
        Some(self.words.so_far())
    }

    fn finish(mut self: Box<Self>) -> Option<String> {
        self.words.take(self.session.finish());
        Some(self.words.so_far())
    }
}

/// The file does not know the language, so it is not the one that was expected.
struct Unknown;

impl Hearing for Unknown {
    fn hear(&mut self, _: &[f32]) -> Option<String> {
        None
    }

    fn finish(self: Box<Self>) -> Option<String> {
        None
    }
}

/// What was said, put together from what the engine reports.
#[derive(Default)]
struct Words {
    /// These never change again.
    sure: String,
    /// These may still become others.
    open: String,
}

impl Words {
    fn take(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    add(&mut self.sure, &words);
                    self.open.clear();
                }
                Event::Replace(words) => {
                    self.sure.clear();
                    add(&mut self.sure, &words);
                }
                Event::Partial { open, tail } => {
                    self.open.clear();
                    add(&mut self.open, &open);
                    add(&mut self.open, &tail);
                }
                // How likely the person has finished. Nobody asks for that yet.
                Event::Eou { .. } => {}
            }
        }
    }

    fn so_far(&self) -> String {
        self.sure.clone() + &self.open
    }
}

/// Every word brings its own space, so the first one has one too. Nobody sees that one: [`Ear`](super::Ear) takes it away.
fn add(text: &mut String, words: &[Word]) {
    for word in words {
        if !word.join {
            text.push(' ');
        }
        let word = without_lone_quote(&word.text, text);
        text.push_str(word);
    }
}

/// The model for Tamil often ends a sentence with a quotation mark that belongs to nothing. It would be typed, too.
fn without_lone_quote<'a>(word: &'a str, before: &str) -> &'a str {
    let opened = word.starts_with('\'') || before.contains(" '");
    match word.strip_suffix('\'') {
        Some(rest) if !opened && rest.ends_with(['.', '?', '!', '।']) => rest,
        _ => word,
    }
}

/// The library knows languages and not regions, and has another name for one of them.
fn name(language: &Language) -> &'static str {
    let code = language.code;
    match code.split_once('-').map_or(code, |(language, _)| language) {
        "nb" => "no",
        language => language,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::LANGUAGES;

    fn word(text: &str) -> Word {
        // Khmer and Chinese are written without spaces, and the library says so for each word.
        let (join, text) = match text.strip_prefix('+') {
            Some(text) => (true, text),
            None => (false, text),
        };
        Word {
            text: text.into(),
            start: 0.0,
            end: 0.0,
            join,
        }
    }

    fn all(text: &str) -> Vec<Word> {
        text.split_whitespace().map(word).collect()
    }

    fn partial(open: &str, tail: &str) -> Event {
        Event::Partial {
            open: all(open),
            tail: all(tail),
        }
    }

    fn after(events: Vec<Event>) -> String {
        let mut words = Words::default();
        words.take(events);
        words.so_far().trim_start().into()
    }

    #[test]
    fn the_words_so_far_are_the_sure_ones_and_then_the_open_ones() {
        assert_eq!(after(vec![]), "");
        assert_eq!(after(vec![partial("Open the", "calc")]), "Open the calc");
        assert_eq!(after(vec![partial("", "Open")]), "Open");
        let events = vec![Event::Commit(all("Open it.")), partial("Then", "close it")];
        assert_eq!(after(events), "Open it. Then close it");
    }

    #[test]
    fn open_words_are_replaced_and_sure_ones_stay() {
        let events = vec![
            partial("Take a screen.", ""),
            partial("Take a screenshot.", "of"),
        ];
        assert_eq!(after(events), "Take a screenshot. of");
        let events = vec![
            partial("Take a", "screen"),
            Event::Commit(all("Take a screenshot.")),
        ];
        assert_eq!(after(events), "Take a screenshot.");
        let events = vec![Event::Commit(all("One.")), Event::Commit(all("Two."))];
        assert_eq!(after(events), "One. Two.");
        let events = vec![
            Event::Commit(all("one two.")),
            Event::Commit(all("three")),
            Event::Replace(all("One, two, three.")),
        ];
        assert_eq!(after(events), "One, two, three.");
    }

    #[test]
    fn a_guess_about_the_end_of_the_speech_changes_no_word() {
        let end = Event::Eou { at: 1.0, p: 0.9 };
        assert_eq!(after(vec![partial("Go back.", ""), end]), "Go back.");
    }

    #[test]
    fn words_that_belong_together_get_no_space() {
        let events = vec![
            Event::Commit(all("\u{1781} +\u{1782}")),
            partial("+\u{1783}", "\u{1784}"),
        ];
        assert_eq!(after(events), "\u{1781}\u{1782}\u{1783} \u{1784}");
        assert_eq!(after(vec![partial("+\u{1781}", "")]), "\u{1781}");
    }

    #[test]
    fn a_quotation_mark_that_closes_nothing_is_not_said() {
        let said = |text| after(vec![Event::Commit(all(text))]);
        assert_eq!(
            said("\u{ba8}\u{bbf}\u{bb2}\u{bcd}.'"),
            "\u{ba8}\u{bbf}\u{bb2}\u{bcd}."
        );
        assert_eq!(said("Where?' There!' Here.'"), "Where? There! Here.");
        assert_eq!(after(vec![partial("Stop.'", "")]), "Stop.");
        for right in ["She said 'stop.'", "'Stop.'", "the dogs' bowl", "don't"] {
            assert_eq!(said(right), right);
        }
    }

    #[test]
    fn the_library_gets_a_language_by_the_name_that_it_knows() {
        let name = |code| name(Language::read(code).unwrap());
        assert_eq!(name("en-IN"), "en");
        assert_eq!(name("pt-BR"), "pt");
        assert_eq!(name("yue-HK"), "yue");
        assert_eq!(name("nb-NO"), "no");
        assert!(LANGUAGES.iter().all(|it| !super::name(it).contains('-')));
    }

    #[test]
    fn files_that_are_no_model_are_not_loaded() {
        let folder = tempfile::tempdir().unwrap();
        let place = |name| folder.path().join(name);
        assert!(load(&place("nothing"), &place("nothing")).is_none());
        for text in [&b""[..], b"12345", &[7; 5000]] {
            std::fs::write(place("model"), text).unwrap();
            assert!(load(&place("model"), &place("model")).is_none());
        }
    }
}
