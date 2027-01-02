//! How openctrl decides, as whole stories: chosen by voice or in the settings, with the keys that a person has, up to the press. The
//! service, the AI and the computer are made up. Everything between them is the real one.

mod said;

use super::early::{a_while, asked, pressed};
use super::*;
use crate::decisions::tests::{has_key_of, key_of};
use crate::draft::fake::{Decisions, Says};
use crate::home;
use openctrl_core::ai::AiTrouble;
use openctrl_core::decisions::{Deciding, DecidingWith, DecisionsFrom, KeyOf};
use openctrl_core::settings::{AiChoice, Settings};
use std::fs;
use std::path::PathBuf;

/// As a person says them.
const SAID: [(Deciding, &str); 5] = [
    (Deciding::AiOnly, "use AI only"),
    (Deciding::AiOnlyAsBefore, "AI only as before"),
    (Deciding::DecisionsFirst, "decisions first"),
    (Deciding::Together, "AI and decisions together"),
    (Deciding::SortFirst, "sort first"),
];
const NEW_NOTE: &str = "make a new note";

/// Somebody with their settings in a file, their keys, and an AI that can be reached.
struct Person {
    desk: Desk,
    tools: FakeTools,
    service: Arc<Decisions>,
    folder: PathBuf,
}

impl Drop for Person {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// What came of the order for a new note.
#[derive(Debug, PartialEq)]
struct Did {
    /// The AI says "Made it", and openctrl itself only "Done".
    end: String,
    asked_ai: usize,
    /// Each question to a decision model.
    asked_for_decisions: Vec<DecisionsFrom>,
}

impl Person {
    /// With an AI of this name, and with a key for each of these companies.
    fn new(name: &str, ai: &str, keys: &[KeyOf]) -> Person {
        let folder = format!("openctrl-test-{}-ways-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let set = Settings {
            ai: Some(AiChoice {
                provider: ai.into(),
                address: None,
                model: "small".into(),
            }),
            ..Settings::default()
        };
        let tools = FakeTools::default();
        home::tests::keeps(&folder, &set, &tools.0.health);
        *tools.0.folder.lock().unwrap() = Some(folder.clone());
        *tools.0.no_questions.lock().unwrap() = true;
        let service = Decisions::saying([]);
        *tools.0.decisions.lock().unwrap() = Some(service.clone());
        for whose in keys {
            has_key_of(&tools.0.keys, *whose);
        }
        let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
        engine.apps.wait();
        let (_, scenes) = Show::new();
        Person {
            desk: Desk { engine, scenes },
            tools,
            service,
            folder,
        }
    }

    /// What openctrl answers, in one piece.
    fn hears_back(&mut self) -> String {
        loop {
            match self.desk.next() {
                Scene::Answer { title, text, .. } => return format!("{title}. {text}"),
                Scene::Done { text, .. } => return text,
                // Whoever speaks in between makes the task wait, and a slow computer has the time to show it.
                Scene::Paused(_) => {}
                other => panic!("{other:?}"),
            }
        }
    }

    fn says(&mut self, words: &str) -> String {
        self.desk.hears(words);
        self.hears_back()
    }

    fn chooses(&self, change: impl FnOnce(&mut Settings)) {
        let mut set = home::look(&self.folder).unwrap();
        change(&mut set);
        home::tests::keeps(&self.folder, &set, &self.tools.0.health);
    }

    /// Both could do it: the decision model is sure of the button, and the AI presses the same one.
    fn is_ready(&self) {
        let replies = [vec![press()], vec![AiStep::Done("Made it".into())]];
        *self.tools.0.replies.lock().unwrap() = replies.map(Ok).into();
        *self.service.says.lock().unwrap() = [Says::Press("New note"), Says::Done].into();
        *self.tools.0.asked.lock().unwrap() = 0;
        self.service.with.lock().unwrap().clear();
    }

    /// So that "AI and decisions together" has one end, however busy the computer is. An AI that is stopped does not think on.
    fn is_quicker_than_the_ai(&self, it: bool) {
        let thinks = Duration::from_secs(if it { 30 } else { 0 });
        *self.tools.0.thinks_for.lock().unwrap() = thinks;
    }

    fn did(&mut self) -> Did {
        let end = self.hears_back();
        let with = self.service.with.lock().unwrap();
        Did {
            end,
            asked_ai: asked(&self.tools),
            asked_for_decisions: with.iter().map(|(from, _)| *from).collect(),
        }
    }

    fn makes_a_note(&mut self) -> Did {
        self.is_ready();
        let before = pressed(&self.tools);
        self.desk.hears(NEW_NOTE);
        let did = self.did();
        assert_eq!(pressed(&self.tools), before + 1, "once, whoever does it");
        did
    }
}

impl Desk {
    /// As the bar does it: the task waits while they speak, and goes on without having heard it.
    fn says_meanwhile(&self, words: &str) {
        assert!(self.engine.wait());
        assert!(self.engine.answers_between(&Wish::spoken(words, None)));
        self.engine.press(Action::Resume);
    }

    /// Waits for this answer. Otherwise it can come so late that it looks like the answer to the next words.
    fn hears_between(&mut self, answer: &str) {
        while !self.said_between().contains(answer) {}
    }

    /// What openctrl answers while the task goes on.
    fn said_between(&mut self) -> String {
        let mut said = None;
        let end = Instant::now() + Duration::from_secs(5);
        while said.is_none() {
            assert!(Instant::now() < end, "it never came");
            match self.scenes.try_recv() {
                // It can come before the task goes on again.
                Ok(Scene::Working(progress) | Scene::Paused(progress)) => said = progress.said,
                Ok(other) => panic!("{other:?}"),
                Err(_) => std::thread::sleep(Duration::from_millis(2)),
            }
        }
        said.unwrap()
    }
}

fn by_the_ai() -> Did {
    Did {
        end: "Made it".into(),
        asked_ai: 2,
        asked_for_decisions: vec![],
    }
}

/// With "Decisions first", it also says that this was all.
fn by_decisions(way: Deciding, from: DecisionsFrom) -> Did {
    let questions = 1 + usize::from(way == Deciding::DecisionsFirst);
    Did {
        end: "Done".into(),
        asked_ai: 0,
        asked_for_decisions: vec![from; questions],
    }
}

/// Each of the five ways, for everybody who has an AI. Whoever has only a coding agent goes on as before, and hears what is missing.
#[test]
fn each_way_works_with_what_a_person_has() {
    for (name, ai, key, from) in [
        ("agent", "Codex", None, None),
        (
            "openai",
            "OpenAI",
            Some(KeyOf::OpenAi),
            Some(DecisionsFrom::OpenAi),
        ),
        (
            "google",
            "Google Gemini",
            Some(KeyOf::Google),
            Some(DecisionsFrom::Gemini),
        ),
        (
            "openrouter",
            "OpenRouter",
            Some(KeyOf::OpenRouter),
            Some(DecisionsFrom::GeminiOverOpenRouter),
        ),
    ] {
        let mut person = Person::new(name, ai, key.as_slice());
        assert_eq!(person.makes_a_note(), by_the_ai(), "{name}: the standard");
        for (way, words) in SAID {
            person.is_quicker_than_the_ai(way == Deciding::Together && from.is_some());
            let answer = person.says(words);
            assert!(
                answer.contains(&format!("“{}” is on", way.name())),
                "{answer}"
            );
            let with_decisions = way.group() == DecidingWith::AiAndDecisions;
            let source = from.filter(|_| with_decisions);
            match source {
                Some(from) => assert!(
                    answer.contains(&format!("The decisions come from {}", from.name())),
                    "{name}: {answer}"
                ),
                None => assert_eq!(answer.contains("needs a key"), with_decisions, "{answer}"),
            }
            let mut did = person.makes_a_note();
            if way == Deciding::Together && source.is_some() {
                assert_eq!(did.asked_ai, 1, "both begin");
                did.asked_ai = 0;
            }
            let expected = source.map_or_else(by_the_ai, |from| by_decisions(way, from));
            assert_eq!(did, expected, "{name} {way:?}");
        }
    }
}

/// The AI is told less in one of the ways, and what the person chose has to get that far.
#[test]
fn only_as_before_the_ai_hears_what_version_0_3_told_it() {
    let mut person = Person::new("as-before", "Codex", &[]);
    for (way, words) in SAID {
        person.says(words);
        person.tools.0.heard.lock().unwrap().clear();
        person.makes_a_note();
        let heard = person.tools.0.heard.lock().unwrap().join("\n");
        let is_told = heard.contains("openctrl waits by itself");
        assert_eq!(is_told, way != Deciding::AiOnlyAsBefore, "{way:?}");
    }
}

/// From nothing to quick decisions, and back, without a keyboard, a mouse or an AI.
#[test]
fn everything_is_set_by_voice_alone() {
    let mut person = Person::new("by-voice", "Codex", &[]);
    let [old, new] = [KeyOf::OpenRouter; 2].map(key_of);
    let old = old.replace("a1B2", "z9Y8");
    person.service.refuses.lock().unwrap().push(old.clone());
    assert!(person.says("decisions first").contains("needs a key"));
    *person.tools.0.copied.lock().unwrap() = old;
    person.desk.hears("use the key I copied");
    let Scene::Problem { title, .. } = person.desk.next() else {
        panic!("a key that nobody takes")
    };
    assert_eq!(title, "I can’t use this OpenRouter key");
    assert_eq!(person.makes_a_note(), by_the_ai());
    *person.tools.0.copied.lock().unwrap() = new.clone();
    let answer = person.says("use the key I copied");
    assert!(answer.contains("Your OpenRouter key works"), "{answer}");
    assert!(!answer.contains(&new[..12]), "nobody reads it out");
    assert!(person.tools.0.copied.lock().unwrap().is_empty());
    let first = DecisionsFrom::GeminiOverOpenRouter;
    let way = Deciding::DecisionsFirst;
    assert_eq!(person.makes_a_note(), by_decisions(way, first));
    let with = person.service.with.lock().unwrap().clone();
    assert!(with.iter().all(|(_, key)| *key == new), "with this key");
    person.says("take the decisions from Jev");
    let jev = DecisionsFrom::JevOverOpenRouter;
    assert_eq!(person.makes_a_note(), by_decisions(way, jev));
    let answer = person.says("what are you using?");
    assert!(answer.contains(jev.name()), "{answer}");
    person.says("use AI only");
    assert_eq!(person.makes_a_note(), by_the_ai());
    person.says("forget my OpenRouter key");
    assert!(person.says("sort first").contains("OpenRouter key"));
    assert_eq!(person.makes_a_note(), by_the_ai());
}

#[test]
fn what_is_chosen_in_the_window_counts_from_the_next_order_on() {
    let mut person = Person::new("window", "Google Gemini", &[KeyOf::Google, KeyOf::OpenAi]);
    for (way, from, asked) in [
        (Deciding::DecisionsFirst, None, Some(DecisionsFrom::Gemini)),
        (
            Deciding::SortFirst,
            Some(DecisionsFrom::OpenAi),
            Some(DecisionsFrom::OpenAi),
        ),
        (Deciding::AiOnly, Some(DecisionsFrom::OpenAi), None),
    ] {
        person.chooses(|set| (set.decides, set.decisions_from) = (way, from));
        let expected = asked.map_or_else(by_the_ai, |from| by_decisions(way, from));
        assert_eq!(person.makes_a_note(), expected, "{way:?}");
    }
}

/// With an AI on this computer the order is done all the same. With any other one, its own words about it are enough.
#[test]
fn without_internet_the_person_hears_it_once() {
    for (way, words) in SAID {
        let mut person = Person::new(&format!("offline-{way:?}"), "Ollama", &[KeyOf::Google]);
        let with_decisions = way.group() == DecidingWith::AiAndDecisions;
        person.says(words);
        *person.service.is_offline.lock().unwrap() = true;
        // Both are asked at the same moment, and an AI that is done first needs nobody else.
        let is_slow = way == Deciding::Together;
        *person.tools.0.thinks_for.lock().unwrap() =
            Duration::from_millis(if is_slow { 700 } else { 0 });
        let first = person.makes_a_note();
        *person.tools.0.thinks_for.lock().unwrap() = Duration::ZERO;
        assert!(first.end.starts_with("Made it"), "{first:?}");
        assert_eq!(first.asked_ai, 2);
        let is_told = first.end.contains("there is no internet connection");
        assert_eq!(is_told, with_decisions, "{first:?}");
        assert_eq!(person.makes_a_note().end, "Made it", "once");
        *person.service.is_offline.lock().unwrap() = false;
        if with_decisions && way != Deciding::Together {
            let again = by_decisions(way, DecisionsFrom::Gemini);
            assert_eq!(person.makes_a_note(), again, "nothing rests");
        }

        let mut person = Person::new(&format!("far-{way:?}"), "Google Gemini", &[KeyOf::Google]);
        person.says(words);
        *person.service.is_offline.lock().unwrap() = true;
        person.is_ready();
        *person.tools.0.replies.lock().unwrap() = [Err(AiTrouble::NoInternet)].into();
        person.desk.hears(NEW_NOTE);
        let Scene::Problem { title, text, .. } = person.desk.next() else {
            panic!("{way:?}: the AI cannot be reached")
        };
        assert!(!format!("{title} {text}").contains("decisions"), "{text}");
        assert_eq!(pressed(&person.tools), 0);
        *person.service.is_offline.lock().unwrap() = false;
        let end = person.makes_a_note().end;
        assert!(["Made it", "Done"].contains(&&*end), "it is over: {end}");
    }
}

/// Somebody notices in the middle of an order that they want it another way. The AI would take the words for a part of the order.
#[test]
fn a_way_that_is_chosen_while_a_task_runs_counts_from_the_next_order_on() {
    for by_voice in [true, false] {
        let mut person = Person::new(&format!("running-{by_voice}"), "Codex", &[KeyOf::Google]);
        person.is_ready();
        let tools = person.tools.clone();
        let thinking = tools.0.thinking.lock().unwrap();
        person.desk.hears(NEW_NOTE);
        eventually(|| asked(&tools) == 1);
        if by_voice {
            person.desk.says_meanwhile("use decisions first");
            let said = person.desk.said_between();
            assert!(said.contains("“Decisions first” is on"), "{said}");
            assert!(said.contains("come from Gemini"), "{said}");
        } else {
            person.chooses(|set| set.decides = Deciding::DecisionsFirst);
        }
        a_while();
        assert_eq!(pressed(&tools), 0, "the AI still thinks");
        drop(thinking);
        assert_eq!(person.did(), by_the_ai(), "as it began");
        assert_eq!(pressed(&tools), 1);
        let heard = tools.0.heard.lock().unwrap().join("\n");
        assert!(!heard.contains("decisions first"), "{heard}");
        let expected = by_decisions(Deciding::DecisionsFirst, DecisionsFrom::Gemini);
        assert_eq!(person.makes_a_note(), expected);

        // And back, while the decision model is asked.
        person.is_ready();
        *person.service.takes.lock().unwrap() = Duration::from_millis(400);
        person.desk.hears(NEW_NOTE);
        eventually(|| person.service.with.lock().unwrap().len() == 1);
        if by_voice {
            person.desk.says_meanwhile("use AI only");
        } else {
            person.chooses(|set| set.decides = Deciding::AiOnly);
        }
        let Did {
            end,
            asked_ai,
            asked_for_decisions,
        } = person.did();
        assert_eq!((end, asked_ai), (expected.end, 0), "as it began");
        // If the pause ended the question, it was put again.
        assert!(asked_for_decisions.starts_with(&expected.asked_for_decisions));
        assert_eq!(person.makes_a_note(), by_the_ai());
    }
}

/// The company takes longer for the key than the AI for the order.
#[test]
fn an_answer_that_comes_after_the_task_is_shown_all_the_same() {
    let mut person = Person::new("late", "Codex", &[]);
    person.is_ready();
    *person.tools.0.copied.lock().unwrap() = key_of(KeyOf::Google);
    let tools = person.tools.clone();
    let (service, thinking) = (person.service.clone(), tools.0.thinking.lock().unwrap());
    person.desk.hears(NEW_NOTE);
    eventually(|| asked(&tools) == 1);
    let company = service.refuses.lock().unwrap();
    person.desk.says_meanwhile("use the key I copied");
    drop(thinking);
    assert_eq!(person.did(), by_the_ai());
    drop(company);
    let answer = person.hears_back();
    assert!(answer.contains("Your Google key works"), "{answer}");
}

/// The press for the first half alone could be wrong for both, so the AI gets all of it.
#[test]
fn a_second_order_while_the_first_one_is_decided_goes_to_the_ai_with_it() {
    for (way, words) in SAID {
        if way.group() == DecidingWith::AiOnly {
            continue;
        }
        let mut person = Person::new(&format!("second-{way:?}"), "Codex", &[KeyOf::Google]);
        person.says(words);
        person.is_ready();
        *person.service.takes.lock().unwrap() = Duration::from_millis(500);
        *person.tools.0.thinks_for.lock().unwrap() = Duration::from_millis(700);
        person.desk.hears(NEW_NOTE);
        eventually(|| person.service.with.lock().unwrap().len() == 1);
        let wish = Wish::spoken("and call it plan", None);
        assert!(person.desk.engine.add(&wish));
        assert_eq!(person.did().end, "Made it", "{way:?}");
        assert_eq!(pressed(&person.tools), 1, "{way:?}");
        let said = person.tools.0.said.lock().unwrap().clone();
        assert!(said.contains(NEW_NOTE), "{way:?}: {said}");
        assert!(said.contains("and call it plan"), "{way:?}: {said}");
    }
}

/// The microphone is open for the next order, something makes a noise, and then the computer rests.
#[test]
fn nothing_goes_out_and_nothing_costs_while_nobody_orders_anything() {
    for (way, words) in SAID {
        let mut person = Person::new(&format!("rests-{way:?}"), "Google Gemini", &[KeyOf::Google]);
        *person.tools.0.price.lock().unwrap() = 0.01;
        person.says(words);
        person.makes_a_note();
        let went_out = |person: &Person| {
            let with = person.service.with.lock().unwrap().len();
            let paid = *person.tools.0.paid.lock().unwrap();
            (asked(&person.tools), with, paid)
        };
        let before = went_out(&person);
        for _ in 0..3 {
            person.desk.engine.is_used(true);
            person.desk.engine.hears("", false);
            person.desk.engine.hears("", true);
            a_while();
            person.desk.engine.is_used(false);
            a_while();
        }
        assert_eq!(went_out(&person), before, "{way:?}");
    }
}
