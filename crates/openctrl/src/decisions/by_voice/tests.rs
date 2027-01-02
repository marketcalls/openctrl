use super::super::copied::tests::made_up;
use super::super::tests::{set, with};
use super::super::{model, service};
use super::*;
use crate::services::tests::FakeStore;
use openctrl_core::Source;
use openctrl_core::ai::AiTrouble;
use openctrl_core::settings::AiChoice;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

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
    health: Arc<Health>,
    undo: Undo,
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
            health: Arc::default(),
            undo: Undo::default(),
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
            undo: &self.undo,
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
    assert_eq!(person.keys.reads(), 0, "nobody needs the key for that");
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
        "\u{201c}Decisions first\u{201d} is on. Google does not take your key for the decisions. My AI decides alone until that is \
         better. Copy a new key, and say \u{201c}use the key I copied\u{201d}. I think with Codex."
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
            "Your Google key works. It is in {KEY_STORE} now. {GONE} \u{201c}Decisions first\u{201d} is on. \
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

/// They chose Gemini, and have a key for it now, at another company.
#[test]
fn a_new_key_is_used_at_once_if_it_has_the_same_model() {
    let first = set(Deciding::DecisionsFirst, Some(DecisionsFrom::Gemini));
    let person = Person::new("same-model", &first, &[]);
    let key = made_up("sk-or-v1-");
    let said = person.says(AboutDeciding::CopiedKey(None), &mut Clip::with(&key));
    assert_eq!(
        said.unwrap(),
        format!(
            "Your OpenRouter key works. It is in {KEY_STORE} now. {GONE} \u{201c}Decisions first\u{201d} is \
             on. The decisions come from Gemini over OpenRouter, with your OpenRouter key. Your keys for OpenAI over OpenRouter \
             and Jev over OpenRouter are here, too."
        )
    );
    let chosen = person.settings().decisions_from;
    assert_eq!(chosen, Some(DecisionsFrom::GeminiOverOpenRouter));

    // Nobody who has just given a key hears how to give one.
    let jev = set(Deciding::Together, Some(DecisionsFrom::JevOverOpenRouter));
    let person = Person::new("another-model", &jev, &[]);
    let key = made_up("AIza");
    let said = person.says(AboutDeciding::CopiedKey(None), &mut Clip::with(&key));
    assert_eq!(
        said.unwrap(),
        format!(
            "Your Google key works. It is in {KEY_STORE} now. {GONE} For Jev over OpenRouter I still need \
             your OpenRouter key. Say \u{201c}take the decisions from Gemini\u{201d} to use this one."
        )
    );
}

/// Or they would have to copy it once more after adding credit.
#[test]
fn a_good_key_without_credit_is_kept_if_there_is_none() {
    let mut person = Person::new("no-credit", &Settings::default(), &[]);
    person.answers = |_| Err(AiTrouble::Limit("Your credit there is used up.".into()));
    let key = made_up("AIza");
    let mut clip = Clip::with(&key);
    let said = person.says(AboutDeciding::CopiedKey(None), &mut clip);
    assert_eq!(
        said.unwrap(),
        format!(
            "Your Google key has no credit. It is kept in {KEY_STORE}. {GONE} Your credit there is used up. \
             Add credit, and say \u{201c}Decisions first\u{201d}."
        )
    );
    assert_eq!(person.keys.read(GOOGLE), Ok(Some(key)));
    assert!(
        person.health.news(true).is_none(),
        "they have just heard it"
    );
    // The one that is there may have some.
    let another = format!("{}x", made_up("AIza"));
    let said = person.says(AboutDeciding::CopiedKey(None), &mut Clip::with(&another));
    let said = said.unwrap_err();
    assert!(said.ends_with("I have not kept it."), "{said}");
    assert_ne!(person.keys.read(GOOGLE), Ok(Some(another)));
}

/// Nothing is wrong with the key, so they need not copy it again.
#[test]
fn after_a_trouble_that_passes_the_key_can_be_tried_again() {
    let troubles: [fn(DecisionsFrom) -> Result<(), AiTrouble>; 3] = [
        |_| Err(AiTrouble::NoInternet),
        |_| Err(AiTrouble::Unreachable("It did not answer in time.".into())),
        |_| Err(AiTrouble::WrongChoice("Nobody has it.".into())),
    ];
    for trouble in troubles {
        let mut person = Person::new("passes", &Settings::default(), &[]);
        person.answers = trouble;
        let mut clip = Clip::with(&made_up("AIza"));
        let said = person.says(AboutDeciding::CopiedKey(None), &mut clip);
        let said = said.unwrap_err();
        let end = "I have not kept it. It is still on your clipboard. Say it again in a moment.";
        assert!(said.ends_with(end), "{said}");
        assert!(clip.0.is_ok());
    }
}

/// Why, and what they can do.
#[test]
fn the_answer_tells_what_is_wrong_and_what_helps() {
    let first = set(Deciding::SortFirst, Some(DecisionsFrom::Gemini));
    let person = Person::new("what-helps", &first, &[GOOGLE, OPENAI]);
    let limit = AiTrouble::Limit("Your credit there is used up.".into());
    person.health.failed(DecisionsFrom::Gemini, &limit);
    assert_eq!(
        person.chooses(AboutDeciding::Which),
        "\u{201c}Sort first\u{201d} is on. The decisions come from Gemini. Your credit there is used up. My AI decides alone until that \
         is better. If you have added credit, say \u{201c}Sort first\u{201d}, and I try it again. Or say \u{201c}take the decisions from \
         any of them\u{201d}. I think with Codex."
    );
    person.chooses(AboutDeciding::From(Source::Any));
    assert_eq!(person.settings().decisions_from, None);
}

/// The system says that there is a key, and does not give it away.
#[test]
fn as_long_as_the_key_store_is_closed_the_answer_says_so() {
    let first = set(Deciding::DecisionsFirst, None);
    let person = Person::new("closed", &first, &[GOOGLE]);
    let model = || model(&first, 0.0, &person.keys, &person.health, &service);
    person.keys.close();
    assert!(model().is_none());
    assert_eq!(
        person.chooses(AboutDeciding::Which),
        "\u{201c}Decisions first\u{201d} is on. But I can\u{2019}t get the key for it, so my AI decides alone: It is locked. I think with \
         Codex."
    );
    person.keys.open();
    assert!(model().is_some());
    let now = person.chooses(AboutDeciding::Which);
    assert!(now.contains("The decisions come from Gemini"), "{now}");
}

#[test]
fn the_choice_before_can_be_brought_back() {
    let first = set(Deciding::Together, Some(DecisionsFrom::OpenAi));
    let person = Person::new("back", &first, &[GOOGLE, OPENAI]);
    let nothing = person.chooses(AboutDeciding::AsBefore);
    assert_eq!(nothing, "I have changed nothing that I could take back.");
    person.chooses(AboutDeciding::WayFrom(Deciding::SortFirst, Source::Gemini));
    let now = person.settings();
    assert_eq!(now.decides, Deciding::SortFirst);
    assert_eq!(now.decisions_from, Some(DecisionsFrom::Gemini));
    let back = person.chooses(AboutDeciding::AsBefore);
    assert!(back.contains("AI and decisions together"), "{back}");
    let now = person.settings();
    assert_eq!(now.decides, Deciding::Together);
    assert_eq!(now.decisions_from, Some(DecisionsFrom::OpenAi));
}

#[test]
fn whoever_wants_to_add_a_key_hears_how() {
    let person = Person::new("how", &Settings::default(), &[OPENAI]);
    let says = |whose| person.chooses(AboutDeciding::AddKey(whose));
    let rest = format!(
        "and say \u{201c}use the key I copied\u{201d}. I try it, and keep it only in {KEY_STORE}."
    );
    assert_eq!(
        says(Some(KeyOf::Google)),
        format!("Copy your key on the page of Google, {rest}")
    );
    assert_eq!(
        says(None),
        format!("Copy your key on the page of the service, {rest}")
    );
    assert_eq!(
        says(Some(KeyOf::OpenAi)),
        format!("Your OpenAI key is here. For another one, copy it on the page of OpenAI, {rest}")
    );
}
