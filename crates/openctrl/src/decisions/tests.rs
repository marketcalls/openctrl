use super::copied::Clipboard;
use super::*;
use crate::ending::Problem;
use crate::home;
use crate::services::tests::FakeStore;
use openctrl_core::AboutDeciding;
use openctrl_core::ai::AiTrouble;
use openctrl_core::decisions::Deciding;
use openctrl_core::settings::AiChoice;
use openctrl_core::task::Outcome;
use openctrl_desktop::keep::NotCopied;
use std::path::Path;
use std::sync::Mutex;

const GOOGLE: &str = "https://generativelanguage.googleapis.com";
const OPENAI: &str = "https://api.openai.com";
const OPENROUTER: &str = "https://openrouter.ai";

pub(super) fn with(keys: &[&str]) -> FakeStore {
    let store = FakeStore::default();
    for whose in keys {
        store.keep(whose, "made-up").unwrap();
    }
    store
}

/// As if they had entered one for an AI of this company.
pub fn has_key_of(keys: &FakeStore, whose: KeyOf) {
    keys.keep(&kept_as(whose), whose.name()).unwrap();
}

/// A key that openctrl takes for one of this company.
pub fn key_of(whose: KeyOf) -> String {
    copied::tests::made_up(match whose {
        KeyOf::Google => "AIza",
        KeyOf::OpenAi => "sk-proj-",
        KeyOf::OpenRouter => "sk-or-v1-",
    })
}

/// What a person has who speaks about how openctrl decides. Nothing lies on the clipboard if `copied` is empty.
pub struct Speaks<'a> {
    pub folder: &'a Path,
    pub spent_today: f64,
    pub keys: &'a FakeStore,
    pub health: &'a Health,
    pub tries: Tries<'a>,
    pub copied: &'a Mutex<String>,
    pub undo: &'a Undo,
}

impl Speaks<'_> {
    pub fn about(&self, about: AboutDeciding) -> Result<Outcome, Problem> {
        struct Lies<'a>(&'a Mutex<String>);
        impl Clipboard for Lies<'_> {
            fn words(&mut self) -> Result<String, NotCopied> {
                let words = self.0.lock().unwrap().clone();
                Some(words)
                    .filter(|it| !it.is_empty())
                    .ok_or(NotCopied::Nothing)
            }
            fn take_away(&mut self) -> bool {
                self.0.lock().unwrap().clear();
                true
            }
        }
        let by_voice = ByVoice {
            folder: self.folder,
            set: home::look(self.folder).unwrap(),
            spent_today: self.spent_today,
            keys: self.keys,
            health: self.health,
            tries: self.tries,
            which_ai: "I think with a fake.".into(),
            undo: self.undo,
        };
        let outcome = by_voice.does(about, &mut Lies(self.copied))?;
        if let AboutDeciding::CopiedKey(_) = about {
            // The key store of the app tells it.
            for whose in COMPANIES {
                self.health.has_new_key(whose);
            }
        }
        Ok(outcome)
    }
}

pub(super) fn set(way: Deciding, from: Option<DecisionsFrom>) -> Settings {
    Settings {
        decides: way,
        decisions_from: from,
        ..Settings::default()
    }
}

fn asked(set: &Settings, keys: &FakeStore) -> Option<DecisionsFrom> {
    model(set, 0.0, keys, &Arc::default(), &service).map(|model| model.from())
}

/// The key for an AI of the same company lies under this name, so nobody has to enter it twice.
#[test]
fn a_key_is_kept_where_the_one_for_the_ai_is() {
    let names = COMPANIES.map(kept_as);
    assert_eq!(names, [GOOGLE, OPENAI, OPENROUTER]);
    for (name, whose) in [
        ("Google Gemini", KeyOf::Google),
        ("OpenAI", KeyOf::OpenAi),
        ("OpenRouter", KeyOf::OpenRouter),
    ] {
        let of_the_ai = Provider::known(name).unwrap().whose_key();
        assert_eq!(of_the_ai, kept_as(whose), "{name}");
    }
}

#[test]
fn the_first_source_with_a_key_is_asked() {
    let first = set(Deciding::DecisionsFirst, None);
    for (keys, expected) in [
        (&[][..], None),
        (&[GOOGLE, OPENAI, OPENROUTER], Some(DecisionsFrom::Gemini)),
        (
            &[OPENAI, OPENROUTER],
            Some(DecisionsFrom::GeminiOverOpenRouter),
        ),
        (&[OPENAI], Some(DecisionsFrom::OpenAi)),
        (&["https://api.anthropic.com"], None),
    ] {
        let store = with(keys);
        assert_eq!(asked(&first, &store), expected, "{keys:?}");
        // Only the one that is used.
        assert_eq!(store.reads(), usize::from(expected.is_some()));
    }
    let jev = set(Deciding::Together, Some(DecisionsFrom::JevOverOpenRouter));
    assert_eq!(asked(&jev, &with(&[GOOGLE])), None);
    assert_eq!(
        asked(&jev, &with(&[GOOGLE, OPENROUTER])),
        Some(DecisionsFrom::JevOverOpenRouter)
    );
}

/// Also while the AI decides alone, because the settings show it before anybody chooses.
#[test]
fn each_source_says_whether_its_key_is_here_and_whether_it_is_asked() {
    let store = with(&[OPENROUTER]);
    for (way, asked) in [
        (Deciding::AiOnly, None),
        (
            Deciding::DecisionsFirst,
            Some(DecisionsFrom::GeminiOverOpenRouter),
        ),
    ] {
        let all = sources(&set(way, None), &store, &Health::default()).unwrap();
        for (source, from) in all.into_iter().zip(DecisionsFrom::ALL) {
            let expected = SourceNow {
                from,
                has_key: from.key() == KeyOf::OpenRouter,
                is_asked: Some(from) == asked,
            };
            assert_eq!(source, expected, "{way:?}");
        }
    }
    assert_eq!(store.reads(), 0);
}

/// Somebody who stays with the AI alone must not be asked for the password of their key store because of this.
#[test]
fn with_the_ai_alone_nobody_looks_for_a_key() {
    struct Nobody;
    impl Keys for Nobody {
        fn keep(&self, _: &str, _: &str) -> Result<(), String> {
            unreachable!()
        }
        fn is_there(&self, _: &str) -> Result<bool, String> {
            unreachable!("nobody may look for a key")
        }
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            unreachable!()
        }
        fn forget(&self, _: &str) -> Result<(), String> {
            unreachable!()
        }
    }
    let health = Arc::default();
    for way in [Deciding::AiOnly, Deciding::AiOnlyAsBefore] {
        let set = set(way, Some(DecisionsFrom::Gemini));
        assert!(model(&set, 0.0, &Nobody, &health, &service).is_none());
        warm_up(&set, &Nobody, &health);
    }
}

#[test]
fn no_decision_goes_over_the_limit_of_the_day() {
    let limited = |cents| Settings {
        daily_limit: cents,
        ..set(Deciding::DecisionsFirst, None)
    };
    let store = with(&[GOOGLE]);
    let is_asked =
        |cents, spent| model(&limited(cents), spent, &store, &Arc::default(), &service).is_some();
    assert!(is_asked(Some(200), 1.99));
    assert!(!is_asked(Some(200), 2.0));
    assert!(is_asked(None, 100.0));
}

/// The sign-in of a coding agent is no key, and it stays where it is.
#[test]
fn a_coding_agent_as_the_ai_brings_no_key() {
    let set = Settings {
        ai: Some(AiChoice {
            provider: "Codex".into(),
            address: None,
            model: "default".into(),
        }),
        ..set(Deciding::DecisionsFirst, None)
    };
    assert_eq!(asked(&set, &with(&[])), None);
    assert_eq!(asked(&set, &with(&[OPENAI])), Some(DecisionsFrom::OpenAi));
}

/// All windows and tasks share what is known. Otherwise nobody would notice for an hour that the new key works.
#[test]
fn whoever_keeps_a_key_has_it_tried_at_once() {
    let shared = Health::shared();
    shared.failed(DecisionsFrom::OpenAi, &AiTrouble::KeyRefused);
    has_new_key("https://api.anthropic.com");
    assert!(shared.at_rest().contains(&DecisionsFrom::OpenAi));
    has_new_key(OPENAI);
    assert!(!shared.at_rest().contains(&DecisionsFrom::OpenAi));
}

fn limit() -> AiTrouble {
    AiTrouble::Limit("The credit at Google Gemini is used up, or a limit is reached.".into())
}

/// The order of the owner: the next one with a key, then the AI alone.
#[test]
fn the_person_hears_once_what_is_wrong_and_who_decides_now() {
    let store = with(&[GOOGLE, OPENAI]);
    let first = set(Deciding::DecisionsFirst, None);
    let health = Health::default();
    assert_eq!(news(&first, &store, &health, true), None);
    health.failed(DecisionsFrom::Gemini, &limit());
    assert_eq!(
        news(&first, &store, &health, true).unwrap(),
        "The decisions come from Gemini. The credit at Google Gemini is used up, or a limit is reached. My AI went on alone. From \
         the next order on, the decisions come from OpenAI. If you have added credit, say \u{201c}Decisions first\u{201d}, and I \
         try it again."
    );
    assert_eq!(news(&first, &store, &health, true), None, "once");
    assert_eq!(
        source_now(&first, &store, &health).unwrap(),
        Some(DecisionsFrom::OpenAi)
    );
    health.failed(DecisionsFrom::OpenAi, &AiTrouble::KeyRefused);
    assert_eq!(
        news(&first, &store, &health, true).unwrap(),
        "OpenAI does not take your key for the decisions. My AI decides alone until that is better. Copy a new key, and say \
         \u{201c}use the key I copied\u{201d}."
    );
    assert!(source_now(&first, &store, &health).unwrap().is_none());
}

#[test]
fn whoever_went_back_to_the_ai_alone_hears_nothing_of_it() {
    let health = Health::default();
    health.failed(DecisionsFrom::Gemini, &limit());
    for way in [Deciding::AiOnly, Deciding::DecisionsFirst] {
        assert_eq!(news(&set(way, None), &with(&[GOOGLE]), &health, true), None);
    }
}

/// Otherwise a company that they did not choose would get their order.
#[test]
fn what_the_person_chose_is_not_replaced_when_it_fails() {
    let store = with(&[GOOGLE, OPENAI]);
    let chosen = set(Deciding::DecisionsFirst, Some(DecisionsFrom::Gemini));
    let health = Health::default();
    health.failed(DecisionsFrom::Gemini, &limit());
    assert!(source_now(&chosen, &store, &health).unwrap().is_none());
    let news = news(&chosen, &store, &health, true).unwrap();
    assert!(
        news.contains("My AI decides alone until that is better."),
        "{news}"
    );
}

/// Or each order waits a second for it.
#[test]
fn after_an_answer_that_did_not_come_the_next_order_asks_somebody_else() {
    let store = with(&[GOOGLE, OPENAI]);
    let first = set(Deciding::DecisionsFirst, None);
    let health = Health::default();
    let slow = AiTrouble::Unreachable("Google Gemini did not answer in time.".into());
    health.failed(DecisionsFrom::Gemini, &slow);
    assert_eq!(
        news(&first, &store, &health, true).unwrap(),
        "The decisions come from Gemini. Google Gemini did not answer in time. My AI went on alone. From the next order on, the \
         decisions come from OpenAI."
    );
    let from = || source_now(&first, &store, &health).unwrap();
    assert_eq!(from(), Some(DecisionsFrom::OpenAi));
    health.failed(DecisionsFrom::Gemini, &slow);
    assert_eq!(
        news(&first, &store, &health, true),
        None,
        "they heard of it"
    );
}

#[test]
fn a_key_store_that_is_locked_leaves_it_to_the_ai_and_says_so_once() {
    let store = with(&[GOOGLE]);
    store.close();
    let first = set(Deciding::DecisionsFirst, None);
    let health = Arc::<Health>::default();
    for told in [true, false] {
        assert!(model(&first, 0.0, &store, &health, &service).is_none());
        let news = news(&first, &store, &health, true);
        assert_eq!(news.is_some(), told);
        if let Some(news) = news {
            assert_eq!(
                news,
                "I could not get the key for the decisions, so my AI did this alone: It is locked."
            );
        }
    }
}

/// With an AI on this computer. In the words of the other troubles, its answers would make no sense.
#[test]
fn without_internet_the_person_hears_just_that() {
    let health = Health::default();
    health.failed(DecisionsFrom::Gemini, &AiTrouble::NoInternet);
    let first = set(Deciding::DecisionsFirst, None);
    assert_eq!(
        news(&first, &with(&[GOOGLE]), &health, true).unwrap(),
        "The decisions come from Gemini, and there is no internet connection. So my AI went on alone."
    );
}
