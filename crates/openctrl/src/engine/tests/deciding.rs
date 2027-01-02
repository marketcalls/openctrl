//! How openctrl decides: the choice by voice, and the ways with a decision model from the sentence to the end. Also what it is asked
//! while they still speak.

use super::early::{a_while, asked, begins, cents, has_a_preset, pressed};
use super::*;
use crate::decisions::tests::has_key_of;
use crate::draft::fake::{Decisions, Says};
use openctrl_core::ai::AiTrouble;
use openctrl_core::decisions::{Deciding, DecisionsFrom, KeyOf};
use openctrl_core::{AboutDeciding, Source};

const WITH_DECISIONS: [Deciding; 3] = [
    Deciding::DecisionsFirst,
    Deciding::Together,
    Deciding::SortFirst,
];
const NEW_NOTE: &str = "make a new note";

/// The AI presses the button and says so, for a cent a request.
fn tools(way: Deciding, says: &[Says]) -> (FakeTools, Arc<Decisions>) {
    let tools = FakeTools::saying([vec![press()], vec![AiStep::Done("Made it".into())]]);
    *tools.0.price.lock().unwrap() = 0.01;
    let decisions = with(&tools, way, says);
    (tools, decisions)
}

fn with(tools: &FakeTools, way: Deciding, says: &[Says]) -> Arc<Decisions> {
    let decisions = Decisions::saying(says.to_vec());
    tools.with_decisions(way, &decisions);
    decisions
}

#[test]
fn a_decision_is_ready_when_the_sentence_is_over_and_nothing_is_pressed_before() {
    for way in WITH_DECISIONS {
        for (words, english) in [
            (NEW_NOTE, None),
            ("नया नोट बनाओ अभी", Some("Make a new note now")),
            ("ஒரு புது குறிப்பை உருவாக்கு", Some("Create a new note.")),
        ] {
            let (tools, decisions) = tools(way, &[Says::Press("New note"), Says::Done]);
            let thinking = tools.0.thinking.lock().unwrap();
            let mut desk = begins(tools.clone());
            desk.so_far(words);
            a_while();
            assert_eq!(decisions.questions(), 0, "they are still speaking");
            desk.engine.hears(words, true);
            eventually(|| decisions.questions() == 1);
            a_while();
            assert_eq!(pressed(&tools), 0, "{way:?}");
            assert!(!desk.engine.is_working());
            assert!(desk.shown().is_empty());
            let with_a_sign = format!("{words}.");
            match english {
                Some(english) => desk.hears_with(&with_a_sign, english),
                None => desk.hears(&with_a_sign),
            }
            assert_eq!(desk.answer(), "Done", "{way:?} {words}");
            assert_eq!(pressed(&tools), 1);
            // The first question is not put again. After the press, "Decisions first" asks what comes next.
            let questions = 1 + usize::from(way == Deciding::DecisionsFirst);
            assert_eq!(decisions.questions(), questions, "{way:?} {words}");
            drop(thinking);
            a_while();
            // The AI was stopped before its reply, or never asked.
            assert_eq!(cents(&tools), questions as f64, "nothing is paid twice");
            assert!(asked(&tools) <= usize::from(way == Deciding::Together));
        }
    }
}

/// Then the AI has begun early, too, and loses nothing.
#[test]
fn if_it_is_not_sure_the_ai_begins_while_they_speak() {
    for way in WITH_DECISIONS {
        for says in [Says::NotSure, Says::Press("Light"), Says::Press("Delete")] {
            let (tools, decisions) = tools(way, &[says, Says::NotSure, Says::NotSure]);
            let mut desk = begins(tools.clone());
            desk.engine.hears(NEW_NOTE, true);
            eventually(|| asked(&tools) == 1);
            a_while();
            assert_eq!(pressed(&tools), 0);
            desk.hears("Make a new note.");
            assert_eq!(desk.answer(), "Made it", "{way:?}");
            assert_eq!((asked(&tools), pressed(&tools)), (2, 1), "not asked twice");
            let questions = decisions.questions();
            a_while();
            assert_eq!(cents(&tools), 2.0 + questions as f64, "{way:?}");
        }
    }
}

/// It is quicker to ask once more than to press something for other words.
#[test]
fn a_decision_for_other_words_or_another_list_is_dropped() {
    for way in WITH_DECISIONS {
        for (words, has_a_bill) in [("make a new note called plan", false), (NEW_NOTE, true)] {
            let (tools, decisions) = tools(way, &[Says::Press("New note"), Says::NotSure]);
            *tools.0.price.lock().unwrap() = 0.0; // all pretend AIs have one bill together
            let mut desk = begins(tools.clone());
            desk.engine.hears(NEW_NOTE, true);
            eventually(|| decisions.questions() == 1);
            a_while();
            *tools.0.has_a_bill.lock().unwrap() = has_a_bill;
            if has_a_bill {
                // So what the AI thought early is of no use either.
                *tools.0.title.lock().unwrap() = " of today".into();
            }
            tools.0.replies.lock().unwrap().clear();
            let replies = [vec![press()], vec![AiStep::Done("Made it".into())]];
            tools.0.replies.lock().unwrap().extend(replies.map(Ok));
            desk.hears(words);
            assert_eq!(desk.answer(), "Made it", "{way:?} {words}");
            assert_eq!(pressed(&tools), 1);
            assert!(decisions.questions() >= 2, "{way:?} {words}");
            // Also the one that came to nothing is paid, and once.
            let questions = decisions.questions();
            eventually(|| cents(&tools) >= questions as f64);
            a_while();
            assert_eq!(cents(&tools), questions as f64, "{way:?} {words}");
        }
    }
}

/// Each model has to be more or less sure before something is pressed. So the answer of one says nothing for another one.
#[test]
fn what_one_source_picked_early_is_not_pressed_for_another() {
    for way in WITH_DECISIONS {
        let says = [Says::Press("New note"), Says::Press("New note"), Says::Done];
        let (tools, decisions) = tools(way, &says);
        has_key_of(&tools.0.keys, KeyOf::OpenAi);
        if way == Deciding::Together {
            // Otherwise the AI can be first, and on a busy computer it is.
            *tools.0.thinks_for.lock().unwrap() = Duration::from_secs(30);
        }
        let mut desk = begins(tools.clone());
        desk.engine.hears(NEW_NOTE, true);
        eventually(|| decisions.questions() == 1);
        a_while();
        *tools.0.decisions_from.lock().unwrap() = Some(DecisionsFrom::OpenAi);
        desk.hears(NEW_NOTE);
        assert_eq!(desk.answer(), "Done", "{way:?}");
        assert_eq!(pressed(&tools), 1);
        let with = decisions.with.lock().unwrap().clone();
        let with: Vec<_> = with.into_iter().map(|(from, _)| from).collect();
        let (first, then) = with.split_first().unwrap();
        assert_eq!(*first, DecisionsFrom::Gemini);
        let questions = 1 + usize::from(way == Deciding::DecisionsFirst);
        assert_eq!(then, vec![DecisionsFrom::OpenAi; questions], "{way:?}");
    }
}

/// Once early, and not once more at the end of the sentence.
#[test]
fn a_service_in_trouble_is_asked_once_and_the_ai_has_begun() {
    // After the first one it rests, and after the other one it is asked again in the next order.
    for trouble in [AiTrouble::KeyRefused, AiTrouble::BrokenReply] {
        for way in WITH_DECISIONS {
            let (tools, decisions) = tools(way, &[Says::Fails(trouble.clone())]);
            let mut desk = begins(tools.clone());
            desk.engine.hears(NEW_NOTE, true);
            eventually(|| asked(&tools) == 1);
            desk.hears(NEW_NOTE);
            desk.answer();
            assert_eq!((asked(&tools), pressed(&tools)), (2, 1), "{way:?}");
            assert_eq!(decisions.questions(), 1, "{way:?}");
            // The service wants its cent for a question that came to nothing, too.
            eventually(|| cents(&tools) >= 3.0);
            a_while();
            assert_eq!(cents(&tools), 3.0, "{way:?} {trouble:?}");
        }
    }
}

/// An answer that is still on its way when the sentence ends is not asked for again.
#[test]
fn a_decision_that_is_on_its_way_is_waited_for() {
    for way in WITH_DECISIONS {
        let (tools, decisions) = tools(way, &[Says::Press("New note"), Says::Done]);
        *decisions.takes.lock().unwrap() = Duration::from_millis(300);
        let thinking = tools.0.thinking.lock().unwrap();
        let mut desk = begins(tools.clone());
        desk.engine.hears(NEW_NOTE, true);
        eventually(|| decisions.questions() == 1);
        desk.hears(NEW_NOTE);
        assert_eq!(desk.answer(), "Done", "{way:?}");
        drop(thinking);
        let questions = 1 + usize::from(way == Deciding::DecisionsFirst);
        assert_eq!((pressed(&tools), decisions.questions()), (1, questions));
    }
}

/// Also not for what needs no AI, and not for more than two tries in a sentence.
#[test]
fn nobody_is_asked_while_nobody_orders_anything() {
    for way in WITH_DECISIONS {
        let (tools, decisions) = tools(way, &[]);
        let desk = begins(tools.clone());
        for words in [
            "",
            "open calculator",
            "scroll down",
            "what is 18 percent of 2450",
        ] {
            desk.engine.hears(words, true);
            a_while();
        }
        assert_eq!((decisions.questions(), asked(&tools)), (0, 0), "{way:?}");
        for words in [
            NEW_NOTE,
            "make a new note now",
            "make a new note now called plan",
        ] {
            desk.engine.hears(words, true);
            a_while();
        }
        assert!(decisions.questions() <= 2, "{way:?}");
        assert_eq!(pressed(&tools), 0);
    }
}

#[test]
fn with_the_ai_alone_no_decision_model_is_asked() {
    for way in [Deciding::AiOnly, Deciding::AiOnlyAsBefore] {
        let (tools, decisions) = tools(way, &[Says::Press("New note")]);
        let mut desk = begins(tools.clone());
        desk.engine.hears(NEW_NOTE, true);
        eventually(|| asked(&tools) == 1);
        desk.hears(NEW_NOTE);
        assert_eq!(desk.answer(), "Made it");
        assert_eq!((asked(&tools), pressed(&tools)), (2, 1));
        assert_eq!((decisions.questions(), cents(&tools)), (0, 2.0), "{way:?}");
    }
}

/// At the end of the answer, and not once more with the next order.
#[test]
fn the_person_hears_once_that_the_service_does_not_work() {
    for way in [Deciding::DecisionsFirst, Deciding::SortFirst] {
        for (trouble, words, questions) in [
            (AiTrouble::KeyRefused, "Google does not take your key", 1),
            (AiTrouble::Limit("No credit.".into()), "No credit.", 1),
            (AiTrouble::Unreachable("Too slow.".into()), "Too slow.", 1),
            (AiTrouble::NoInternet, "no internet", 4),
        ] {
            let fails = || Says::Fails(trouble.clone());
            let (tools, decisions) = tools(way, &[fails(), fails(), fails(), fails()]);
            let mut desk = Desk::with(tools.clone(), NEW_NOTE);
            let Scene::Answer { title, text, .. } = desk.next() else {
                panic!("{way:?} {trouble:?}");
            };
            assert_eq!(title, "Made it");
            assert!(text.contains(words), "{text}");
            assert!(text.to_lowercase().contains("my ai"), "{text}");
            for _ in 0..3 {
                let replies = [vec![press()], vec![AiStep::Done("Made it".into())]];
                tools.0.replies.lock().unwrap().extend(replies.map(Ok));
                desk.hears(NEW_NOTE);
                let scene = desk.next();
                let is_all = matches!(&scene, Scene::Done { text, .. } if text == "Made it");
                assert!(is_all, "{way:?} {trouble:?}: {scene:?}");
            }
            assert_eq!(decisions.questions(), questions, "then it is left alone");
            assert_eq!(tools.0.pressed.lock().unwrap().to_owned(), 4);
        }
    }
}

/// No AI hears any of it.
#[test]
fn how_openctrl_decides_is_chosen_by_voice() {
    let tools = FakeTools::default();
    *tools.0.no_ai.lock().unwrap() = true;
    let mut desk = Desk::with(tools.clone(), "Decisions first.");
    assert_eq!(desk.answer(), "It is another way now");
    for words in [
        "use AI and decisions together",
        "sirf AI use karo",
        "take the decisions from Jev",
        "what are you using?",
        "use the key I copied",
    ] {
        desk.then(words);
        assert_eq!(desk.answer(), "It is another way now", "{words}");
    }
    let jev = Source::Exactly(DecisionsFrom::JevOverOpenRouter);
    assert_eq!(
        *tools.0.about_deciding.lock().unwrap(),
        [
            AboutDeciding::Way(Deciding::DecisionsFirst),
            AboutDeciding::Way(Deciding::Together),
            AboutDeciding::Way(Deciding::AiOnly),
            AboutDeciding::From(jev),
            AboutDeciding::Which,
            AboutDeciding::CopiedKey(None),
        ]
    );
    assert_eq!(*tools.0.asked.lock().unwrap(), 0);
}

/// It looks like one of these sentences, and it is work.
#[test]
fn an_order_that_begins_like_a_choice_is_done() {
    let says = || vec![press(), AiStep::Done("Sorted".into())];
    let tools = FakeTools::saying([says(), says()]);
    let mut desk = Desk::with(tools.clone(), "sort first the mails from today");
    assert_eq!(desk.answer(), "Sorted");
    desk.then("use AI only for this letter");
    assert_eq!(desk.answer(), "Sorted");
    assert!(tools.0.about_deciding.lock().unwrap().is_empty());
}

/// Each of them would be paid, and then nobody would need the answer.
#[test]
fn in_none_of_the_ways_anybody_is_asked_early_for_a_picture() {
    for way in Deciding::ALL {
        let (tools, decisions) = tools(way, &[]);
        has_a_preset(&tools);
        for words in [
            "take my report picture",
            "take a picture of this window and put a red arrow on Save",
        ] {
            let desk = begins(tools.clone());
            desk.engine.hears(words, true);
            a_while();
            let questions = (asked(&tools), decisions.questions());
            assert_eq!(questions, (0, 0), "{way:?}: {words}");
        }
    }
}
