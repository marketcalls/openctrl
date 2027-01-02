use super::super::copied::tests::made_up;
use super::super::tests::{set, with};
use super::*;
use crate::services::tests::FakeStore;
use openctrl_core::Source;
use openctrl_core::ai::AiTrouble;
use openctrl_core::settings::AiChoice;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

const GOOGLE: &str = "https://generativelanguage.googleapis.com";
const OPENAI: &str = "https://api.openai.com";
const OPENROUTER: &str = "https://openrouter.ai";

/// What lies there. Nothing if the system does not give it away.
struct Clip(Result<String, NotCopied>, bool);

impl Clip {
    fn with(words: &str) -> Clip {
        Clip(Ok(words.into()), true)
    }
}

impl Clipboard for Clip {
    fn words(&mut self) -> Result<String, NotCopied> {
        self.0.clone()
    }

    fn take_away(&mut self) -> bool {
        if self.1 {
            self.0 = Err(NotCopied::Nothing);
        }
        self.1
    }
}

/// A person with these keys and settings, who speaks.
struct Person {
    folder: PathBuf,
    keys: FakeStore,
    health: Health,
    /// Which source was tried with which key.
    tried: RefCell<Vec<(DecisionsFrom, String)>>,
    answers: fn(DecisionsFrom) -> Result<(), AiTrouble>,
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Person {
    fn new(name: &str, set: &Settings, keys: &[&str]) -> Person {
        let folder = format!("openctrl-test-{}-decide-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("settings.json"), set.write()).unwrap();
        Person {
            folder,
            keys: with(keys),
            health: Health::default(),
            tried: RefCell::default(),
            answers: |_| Ok(()),
        }
    }

    fn settings(&self) -> Settings {
        home::look(&self.folder).unwrap()
    }

    fn says(&self, about: AboutDeciding, clip: &mut Clip) -> Result<String, String> {
        let by_voice = ByVoice {
            folder: &self.folder,
            set: self.settings(),
            spent_today: 0.5,
            keys: &self.keys,
            health: &self.health,
            tries: &|from, key| {
                self.tried.borrow_mut().push((from, key.into()));
                (self.answers)(from)
            },
            which_ai: "I think with Codex.".into(),
        };
        match by_voice.does(about, clip) {
            Ok(Outcome::Said(text)) => Ok(text),
            Ok(other) => Ok(format!("{other:?}")),
            Err(problem) => Err(problem.words()),
        }
    }

    fn chooses(&self, about: AboutDeciding) -> String {
        self.says(about, &mut Clip::with("")).unwrap()
    }
}

#[test]
fn each_way_is_kept_and_the_answer_says_what_is_on() {
    let person = Person::new("ways", &Settings::default(), &[GOOGLE]);
    for (way, expected) in [
        (
            Deciding::DecisionsFirst,
            "\u{201c}Decisions first\u{201d} is on. The decisions come from Gemini, with your Google key.",
        ),
        (
            Deciding::Together,
            "\u{201c}AI and decisions together\u{201d} is on. The decisions come from Gemini, with your Google key.",
        ),
        (
            Deciding::SortFirst,
            "\u{201c}Sort first\u{201d} is on. The decisions come from Gemini, with your Google key.",
        ),
        (
            Deciding::AiOnlyAsBefore,
            "\u{201c}AI only, as before\u{201d} is on. My AI decides everything, and I ask it as in version 0.3.",
        ),
        (
            Deciding::AiOnly,
            "\u{201c}AI only\u{201d} is on. My AI decides everything.",
        ),
    ] {
        assert_eq!(person.chooses(AboutDeciding::Way(way)), expected);
        assert_eq!(person.settings().decides, way);
        let which = person.chooses(AboutDeciding::Which);
        assert_eq!(which, format!("{expected} I think with Codex."));
    }
    assert_eq!(person.keys.reads.get(), 0, "nobody needs the key for that");
}

/// The choice is not lost, and nobody is left without a way on.
#[test]
fn without_a_key_the_choice_is_kept_and_the_answer_says_which_key_fits() {
    let person = Person::new("no-key", &Settings::default(), &[]);
    assert_eq!(
        person.chooses(AboutDeciding::Way(Deciding::DecisionsFirst)),
        "\u{201c}Decisions first\u{201d} is on. But it needs a key, and there is none yet. Until then my AI decides alone. A key of \
         Google, OpenAI or OpenRouter fits. Copy one, and say \u{201c}use the key I copied\u{201d}."
    );
    assert_eq!(person.settings().decides, Deciding::DecisionsFirst);
    person.keys.keep(GOOGLE, "made-up").unwrap();
    let jev = Source::Exactly(DecisionsFrom::JevOverOpenRouter);
    assert_eq!(
        person.chooses(AboutDeciding::From(jev)),
        "\u{201c}Decisions first\u{201d} is on. But for Jev over OpenRouter I need your OpenRouter key. Until then my AI decides \
         alone. Copy one, and say \u{201c}use the key I copied\u{201d}. Or say \u{201c}take the decisions from Gemini\u{201d}."
    );
    let chosen = person.settings().decisions_from;
    assert_eq!(chosen, Some(DecisionsFrom::JevOverOpenRouter));
}

#[test]
fn a_source_is_taken_where_its_key_is() {
    let person = Person::new("source", &Settings::default(), &[OPENROUTER, OPENAI]);
    // Nobody names a source to have it not asked.
    assert_eq!(
        person.chooses(AboutDeciding::From(Source::Gemini)),
        "\u{201c}Decisions first\u{201d} is on. The decisions come from Gemini over OpenRouter, with your OpenRouter key. Your keys \
         for OpenAI, OpenAI over OpenRouter and Jev over OpenRouter are here, too."
    );
    person.chooses(AboutDeciding::Way(Deciding::SortFirst));
    person.chooses(AboutDeciding::From(Source::OpenAi));
    let now = person.settings();
    assert_eq!(now.decides, Deciding::SortFirst, "only the source changes");
    assert_eq!(now.decisions_from, Some(DecisionsFrom::OpenAi));
    person.chooses(AboutDeciding::From(Source::Any));
    assert_eq!(person.settings().decisions_from, None);
}

#[test]
fn the_answer_says_why_the_ai_decides_alone() {
    let first = set(Deciding::DecisionsFirst, Some(DecisionsFrom::Gemini));
    let person = Person::new("alone", &first, &[GOOGLE]);
    let refused = AiTrouble::KeyRefused;
    person.health.failed(DecisionsFrom::Gemini, &refused);
    assert_eq!(
        person.chooses(AboutDeciding::Which),
        "\u{201c}Decisions first\u{201d} is on. But Gemini does not work at the moment, so my AI decides alone. I think with Codex."
    );
    // They may have added credit, and this is how they say so.
    let again = person.chooses(AboutDeciding::Way(Deciding::DecisionsFirst));
    assert!(again.ends_with("with your Google key."), "{again}");
    let limited = Settings {
        daily_limit: Some(50),
        ..first
    };
    let person = Person::new("limit", &limited, &[GOOGLE]);
    let now = person.chooses(AboutDeciding::Which);
    assert!(
        now.contains("the limit for today is reached, so my AI decides alone until tomorrow"),
        "{now}"
    );
}

#[test]
fn a_copied_key_is_tried_kept_and_taken_off_the_clipboard() {
    let first = set(Deciding::DecisionsFirst, None);
    let person = Person::new("copied", &first, &[]);
    let key = made_up("AIza");
    let mut clip = Clip::with(&format!("  {key}\n"));
    let said = person.says(AboutDeciding::CopiedKey(None), &mut clip);
    let said = said.unwrap();
    assert_eq!(
        said,
        format!(
            "Your Google key works. It is in {KEY_STORE} now. It is no longer on your clipboard. \u{201c}Decisions first\u{201d} is on. \
             The decisions come from Gemini, with your Google key."
        )
    );
    assert_eq!(
        *person.tried.borrow(),
        [(DecisionsFrom::Gemini, key.clone())]
    );
    assert_eq!(person.keys.read(GOOGLE), Ok(Some(key)));
    assert_eq!(clip.0, Err(NotCopied::Nothing));
}

#[test]
fn a_key_for_another_way_or_source_is_kept_and_the_answer_says_how_to_use_it() {
    let person = Person::new("for-later", &Settings::default(), &[]);
    let mut clip = Clip(Ok(made_up("AIza")), false);
    let said = person.says(AboutDeciding::CopiedKey(None), &mut clip);
    let said = said.unwrap();
    assert!(
        said.contains("I could not take it off your clipboard."),
        "{said}"
    );
    assert!(
        said.ends_with(
            "My AI still decides alone. Say \u{201c}Decisions first\u{201d} to change that."
        ),
        "{said}"
    );
    assert_eq!(person.settings().decides, Deciding::AiOnly);
    let jev = set(Deciding::Together, Some(DecisionsFrom::JevOverOpenRouter));
    let person = Person::new("other-source", &jev, &[OPENROUTER]);
    let said = person.says(
        AboutDeciding::CopiedKey(Some(KeyOf::OpenAi)),
        &mut Clip::with(&made_up("")),
    );
    let said = said.unwrap();
    assert!(
        said.ends_with("Say \u{201c}take the decisions from OpenAI\u{201d} to use this one."),
        "{said}"
    );
    let chosen = person.settings().decisions_from;
    assert_eq!(chosen, Some(DecisionsFrom::JevOverOpenRouter));
}

/// The wrong company would get it, or a password that lay there by chance.
#[test]
fn nobody_gets_a_key_that_is_not_theirs() {
    let person = Person::new("not-theirs", &Settings::default(), &[]);
    for (words, named, expected) in [
        (
            made_up("AIza"),
            Some(KeyOf::OpenAi),
            "This is no OpenAI key",
        ),
        (
            made_up("sk-"),
            None,
            "I can\u{2019}t tell whose key this is",
        ),
        (
            made_up("sk-ant-api03-"),
            Some(KeyOf::OpenAi),
            "What you copied is no key that I can use",
        ),
        (
            "The blue house at the end of the street".into(),
            Some(KeyOf::Google),
            "What you copied is no key that I can use",
        ),
    ] {
        let mut clip = Clip::with(&words);
        let said = person.says(AboutDeciding::CopiedKey(named), &mut clip);
        let said = said.unwrap_err();
        assert!(said.starts_with(expected), "{said}");
        assert!(said.contains("I have sent it to nobody."), "{said}");
        assert!(!said.contains(&words), "nobody reads it out");
        assert_eq!(clip.0, Ok(words), "it stays");
    }
    assert!(person.tried.borrow().is_empty());
}

#[test]
fn a_key_that_does_not_work_replaces_none() {
    let mut person = Person::new("refused", &Settings::default(), &[GOOGLE]);
    person.answers = |_| Err(AiTrouble::KeyRefused);
    let mut clip = Clip::with(&made_up("AIza"));
    let said = person.says(AboutDeciding::CopiedKey(None), &mut clip);
    assert_eq!(
        said.unwrap_err(),
        "I can\u{2019}t use this Google key. Google does not take this key. I have not kept it."
    );
    assert_eq!(person.keys.read(GOOGLE), Ok(Some("made-up".into())));
    assert!(clip.0.is_ok());
}

/// A key of a router can be good although one of the models is not there for it.
#[test]
fn a_key_works_if_one_of_its_models_answers() {
    let mut person = Person::new("one-of-them", &Settings::default(), &[]);
    person.answers = |from| match from {
        DecisionsFrom::GeminiOverOpenRouter => Err(AiTrouble::WrongChoice("Nobody has it.".into())),
        _ => Ok(()),
    };
    let mut clip = Clip::with(&made_up("sk-or-v1-"));
    person
        .says(AboutDeciding::CopiedKey(None), &mut clip)
        .unwrap();
    assert_eq!(person.keys.is_there(OPENROUTER), Ok(true));
    let tried: Vec<_> = person
        .tried
        .borrow()
        .iter()
        .map(|(from, _)| *from)
        .collect();
    assert_eq!(
        tried,
        [
            DecisionsFrom::GeminiOverOpenRouter,
            DecisionsFrom::OpenAiOverOpenRouter
        ]
    );
}

#[test]
fn a_clipboard_without_a_key_is_told_in_words() {
    let person = Person::new("clipboard", &Settings::default(), &[]);
    let says = |why| {
        let about = AboutDeciding::CopiedKey(None);
        person.says(about, &mut Clip(Err(why), true))
    };
    let nothing = says(NotCopied::Nothing).unwrap_err();
    assert!(
        nothing.starts_with("I see no key that you copied."),
        "{nothing}"
    );
    let closed = says(NotCopied::Closed).unwrap_err();
    assert!(closed.contains("say it again"), "{closed}");
    assert_eq!(says(NotCopied::Stopped), Ok("Stopped".into()));
}

#[test]
fn the_ai_and_the_decisions_share_one_key() {
    let ai = |provider: &str| {
        Some(AiChoice {
            provider: provider.into(),
            address: None,
            model: "made-up".into(),
        })
    };
    let first = Settings {
        ai: ai("Google Gemini"),
        ..set(Deciding::DecisionsFirst, None)
    };
    let person = Person::new("forget", &first, &[GOOGLE, OPENAI]);
    let google = AboutDeciding::ForgetKey(KeyOf::Google);
    assert_eq!(
        person.says(google, &mut Clip::with("")).unwrap_err(),
        "I have kept your Google key. Your AI needs it, too. Choose another AI before."
    );
    assert_eq!(
        person.chooses(AboutDeciding::ForgetKey(KeyOf::OpenRouter)),
        "There is no OpenRouter key here."
    );
    let mut clip = Clip::with(&made_up("AIza"));
    let said = person
        .says(AboutDeciding::CopiedKey(None), &mut clip)
        .unwrap();
    assert!(
        said.contains(" now. Your AI uses it from now on, too. It is no"),
        "{said}"
    );
    // The sign-in of an agent is not this key.
    let agent = Settings {
        ai: ai("Antigravity"),
        ..first
    };
    fs::write(person.folder.join("settings.json"), agent.write()).unwrap();
    assert_eq!(
        person.chooses(google),
        "Your Google key is gone. \u{201c}Decisions first\u{201d} is on. The decisions come from OpenAI, with your OpenAI key."
    );
    assert_eq!(person.keys.is_there(GOOGLE), Ok(false));
}
