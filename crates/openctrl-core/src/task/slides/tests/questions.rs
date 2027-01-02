//! Whoever orders a presentation gets it, and not a question or an outline. In both modes, because nothing is sent, paid or deleted.

use super::*;

const OUTLINE: &str = "1. Water is everywhere\n2. Where it comes from\n3. How much a house needs\n4. What it costs\n5. How to \
                       save it\n6. Rain\n7. Rivers\n8. What you can do today";
const ORDERS: [&str; 4] = [
    ORDERED,
    "पानी पर आठ स्लाइड की एक प्रेजेंटेशन बनाओ",
    "paani par ek presentation banao",
    "தண்ணீர் பத்தி ஒரு ppt பண்ணு",
];

fn ask(question: &str, choices: &[&str]) -> Cue {
    let choices = choices.iter().map(|it| (*it).into()).collect();
    step(Step::Ask(question.into(), choices))
}

fn say(text: &str) -> Cue {
    step(Step::Say(text.into()))
}

/// The same in both modes: the person wants no questions, and the person wants some.
fn in_both_modes(test: impl Fn(bool)) {
    [true, false].into_iter().for_each(test);
}

fn text_of(report: &Report) -> &str {
    match &report.outcome {
        Outcome::Done(text) | Outcome::Said(text) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn no_question_about_a_presentation_gets_through() {
    for (question, choices) in [
        ("How many slides should it have?", &[][..]),
        ("How many slides do you want?", &["5", "10", "20"]),
        (
            "Which style do you want?",
            &["Modern", "Classic", "Playful"],
        ),
        ("What should be on the first slide?", &[]),
        ("Who is the audience?", &["Students", "Colleagues"]),
        ("Shall I make it now?", &["Yes", "No"]),
        ("Is this outline fine?", &[]),
        ("Which colors do you like?", &[]),
        ("कितनी स्लाइड चाहिए?", &[]),
        ("कौन सी शैली चाहिए?", &["आधुनिक", "सरल"]),
        ("क्या मैं बनाऊँ?", &[]),
        ("எத்தனை ஸ்லைடு வேணும்?", &[]),
        ("எந்த ஸ்டைல் வேணும்?", &["Modern", "Simple"]),
        ("இது ஓகேவா?", &[]),
    ] {
        in_both_modes(|wants_no_questions| {
            for words in ORDERS {
                let (mut stage, presents) = desk([
                    says([ask(question, choices)]),
                    says([makes("Water", 8), done("It is open.")]),
                ]);
                stage.person.wants_no_questions = wants_no_questions;
                let report = stage.play(words);
                nobody_was_asked(&stage);
                assert_eq!(says_done(&report), "It is open.", "{question} {words}");
                assert_eq!(presents.titles("Water").len(), 8);
                contains(&stage.told_ai(1), "make_slides");
            }
        });
    }
}

/// How many, which look and "is this fine" are never for them, however often it asks.
#[test]
fn an_ai_that_only_ever_asks_about_the_slides_ends_without_a_question() {
    for question in [
        "How many slides should it have?",
        "Which style do you want?",
        "Shall I make it now?",
        "कितनी स्लाइड चाहिए?",
        "எந்த ஸ்டைல் வேணும்?",
    ] {
        in_both_modes(|wants_no_questions| {
            let (mut stage, _) = desk([]);
            stage.person.wants_no_questions = wants_no_questions;
            stage.ai.otherwise = Some(Box::new(move |_| says([ask(question, &[])])));
            stage.play(ORDERED);
            nobody_was_asked(&stage);
            assert!(stage.requests() <= 6, "{question} {}", stage.requests());
        });
    }
}

#[test]
fn an_outline_is_not_the_work() {
    let asks = format!("{OUTLINE}\n\nShall I make the presentation like this?");
    let offers = format!("{OUTLINE}\n\nTell me if you want any changes, and I will create it.");
    let hindi = format!("{OUTLINE}\n\nक्या मैं इसे बनाऊँ?");
    let firsts: [&dyn Fn() -> Says; 8] = [
        &|| says([say(OUTLINE)]),
        &|| says([say(&asks)]),
        &|| says([say(&offers)]),
        &|| says([say(&hindi)]),
        &|| says([done(OUTLINE)]),
        &|| says([say(OUTLINE), ask("Does this look good?", &["Yes", "No"])]),
        &|| says([done("How many slides would you like?")]),
        &|| says([say("I can make that for you. Which style do you prefer?")]),
    ];
    for (at, first) in firsts.iter().enumerate() {
        in_both_modes(|wants_no_questions| {
            for words in ORDERS {
                let made = says([makes("Water", 8), done("It is open.")]);
                let (mut stage, presents) = desk([first(), made]);
                stage.person.wants_no_questions = wants_no_questions;
                let report = stage.play(words);
                nobody_was_asked(&stage);
                assert_eq!(says_done(&report), "It is open.", "{at} {words}");
                assert_eq!(presents.calls().len(), 2);
                contains(&stage.told_ai(1), "make_slides");
            }
        });
    }
}

/// Many say the name of an app instead of "presentation". It can be any that is installed, and not only the one that the system takes.
#[test]
fn the_name_of_an_app_orders_a_presentation_too() {
    for words in [
        "make a Lampmaker with eight slides about water",
        "make a lamp maker about water",
        "पानी पर एक लैंपमेकर बनाओ",
        "தண்ணீர் பத்தி ஒரு லேம்ப்மேக்கர் பண்ணு",
    ] {
        in_both_modes(|wants_no_questions| {
            let made = says([makes("Water", 8), done("It is open.")]);
            let (mut stage, presents) = desk([says([say(OUTLINE)]), made]);
            let second = slides_app("Example Lampmaker", "example.lampmaker");
            presents.apps.borrow_mut().push(second);
            stage.person.wants_no_questions = wants_no_questions;
            let report = stage.play(words);
            nobody_was_asked(&stage);
            assert_eq!(says_done(&report), "It is open.", "{words}");
            assert_eq!(presents.titles("Water").len(), 8);
        });
    }
}

/// They get what there is, and it does not go on for ever.
#[test]
fn an_ai_that_only_writes_outlines_ends_with_what_there_is() {
    in_both_modes(|wants_no_questions| {
        let (mut stage, presents) = desk([]);
        stage.person.wants_no_questions = wants_no_questions;
        stage.ai.otherwise = Some(Box::new(|_| says([say(OUTLINE)])));
        let report = stage.play(ORDERED);
        assert_eq!(text_of(&report), OUTLINE);
        assert_eq!(stage.requests(), 2);

        stage.ai.otherwise = Some(Box::new(|_| {
            says([say(OUTLINE), ask("Is this outline fine?", &["Yes", "No"])])
        }));
        let report = stage.play(ORDERED);
        nobody_was_asked(&stage);
        let found_out = report.so_far.found_out.clone().unwrap_or_default();
        let all = format!("{found_out}{:?}", report.outcome);
        assert!(all.contains("Water is everywhere"), "{report:?}");
        assert_eq!(presents.calls(), [""; 0]);

        // It says why, and the outline is not lost.
        let (mut stage, _) = desk([
            says([say(OUTLINE)]),
            says([say("I cannot make a presentation here.")]),
        ]);
        stage.person.wants_no_questions = wants_no_questions;
        let report = stage.play(ORDERED);
        contains(text_of(&report), "Water is everywhere");
        contains(text_of(&report), "I cannot make a presentation here.");
    });
}

/// Ten are there, fifty are not. Nobody has to say "go on".
#[test]
fn an_ai_that_asks_after_every_portion_still_writes_all_of_them() {
    let between: [&dyn Fn() -> Cue; 5] = [
        &|| ask("Shall I go on with the next ten?", &["Yes", "No"]),
        &|| ask("Does this look good so far?", &[]),
        &|| done("The first slides are there."),
        &|| say("Ten slides are ready. Should I continue?"),
        &|| ask("अगली दस स्लाइड बनाऊँ?", &[]),
    ];
    for (at, between) in between.iter().enumerate() {
        in_both_modes(|wants_no_questions| {
            let part = |ten: usize| order(portion("Maps", ten * 10 - 9..=ten * 10, ten < 6));
            let (mut stage, presents) = desk([
                says([part(1), between()]),
                says([part(2), between()]),
                says([part(3), between()]),
                says([part(4), between()]),
                says([part(5), between()]),
                says([part(6), done("They are open.")]),
            ]);
            stage.person.wants_no_questions = wants_no_questions;
            let report = stage.play("make a presentation with sixty slides about maps");
            nobody_was_asked(&stage);
            assert_eq!(says_done(&report), "They are open.", "{at}");
            assert_eq!(presents.titles("Maps").len(), 60);
            assert_eq!(presents.calls().len(), 7);
        });
    }
}

/// An AI that changed its mind is believed, and the person gets the slides that are there.
#[test]
fn fewer_slides_than_announced_are_shown_in_the_end() {
    let (mut stage, presents) = desk([
        says([
            order(portion("Maps", 1..=10, true)),
            done("The presentation is open."),
        ]),
        says([done("The presentation is open.")]),
    ]);
    let report = stage.play("make a presentation about maps");
    assert_eq!(says_done(&report), "The presentation is open.");
    contains(&stage.told_ai(1), "You announced more slides");
    assert_eq!(
        presents.calls(),
        ["write 10 into Maps", "open Maps in Slides"]
    );
}

/// Once it is made, nobody is asked whether they like it. They see it, and say so.
#[test]
fn nobody_is_asked_whether_it_is_good() {
    for question in [
        "Does this look good?",
        "Do you want another style?",
        "Should I add more slides?",
        "कैसा लगा?",
        "எப்படி இருக்கு?",
    ] {
        in_both_modes(|wants_no_questions| {
            let (mut stage, _) = desk([
                says([makes("Water", 8), ask(question, &[])]),
                says([done("It is open.")]),
            ]);
            stage.person.wants_no_questions = wants_no_questions;
            let report = stage.play(ORDERED);
            nobody_was_asked(&stage);
            assert_eq!(says_done(&report), "It is open.", "{question}");
        });
    }
}

#[test]
fn what_only_they_know_gets_through() {
    for (words, question, choices) in [
        (
            "make a presentation about water for Sam",
            "Which Sam do you mean?",
            &["Sam Lee", "Sam Roy"][..],
        ),
        (
            "make a presentation about the water bill on our account",
            "Please sign in to your account first, then say go on.",
            &[],
        ),
        // They have not said what it is about.
        (
            "make a presentation",
            "What should the presentation be about?",
            &[],
        ),
        (
            "please make me a presentation with ten slides",
            "Which topic?",
            &[],
        ),
        ("एक प्रेजेंटेशन बनाओ", "किस विषय पर?", &[]),
        ("ஒரு ppt பண்ணு", "எதைப் பத்தி?", &[]),
    ] {
        in_both_modes(|wants_no_questions| {
            let (mut stage, presents) = desk([
                says([ask(question, choices)]),
                says([makes("Water", 8), done("It is open.")]),
            ]);
            stage.person.wants_no_questions = wants_no_questions;
            stage.person.answers.push_back(Wish {
                words: "water".into(),
                ..Wish::default()
            });
            stage.play(words);
            assert_eq!(stage.person.questions, [question], "{words}");
            assert_eq!(presents.titles("Water").len(), 8);
        });
    }
    // They have said it.
    let (mut stage, _) = desk([
        says([ask("What should the presentation be about?", &[])]),
        says([makes("Water", 8), done("It is open.")]),
    ]);
    stage.play(ORDERED);
    nobody_was_asked(&stage);
}

/// Somebody else made it, so openctrl works in the app. That is no presentation that is missing.
#[test]
fn work_in_the_app_itself_is_not_sent_back() {
    for words in [
        "make the heading on slide 3 larger",
        "add a slide about costs",
        "delete slide 2",
    ] {
        in_both_modes(|wants_no_questions| {
            let (mut stage, _) = desk([says([press("Larger"), done("Done.")])]);
            let mut deck = pane(
                3,
                "Slides",
                "From Sam - Slides",
                vec![button("Larger", Effect::Switch)],
            );
            deck.window.app = slides_app("Slides", "example.slides");
            stage.world.borrow_mut().show(deck);
            stage.world.borrow_mut().rules = None;
            stage.person.wants_no_questions = wants_no_questions;
            let report = stage.play(words);
            assert!(stage.requests() <= 2, "{words}");
            assert!(
                !stage
                    .told_ai(stage.requests() - 1)
                    .contains("make_slides now")
            );
            assert!(
                !matches!(report.outcome, Outcome::AiFailed(_)),
                "{report:?}"
            );
        });
    }
}

#[test]
fn whoever_only_wants_to_know_something_gets_an_answer() {
    for words in [
        "give me an outline for a presentation about water",
        "what makes a good presentation?",
        "how many slides does a talk of ten minutes need?",
        "tell me how to make a presentation",
    ] {
        in_both_modes(|wants_no_questions| {
            let (mut stage, _) = desk([says([say(OUTLINE)])]);
            stage.person.wants_no_questions = wants_no_questions;
            let report = stage.play(words);
            assert_eq!(text_of(&report), OUTLINE, "{words}");
            assert_eq!(stage.requests(), 1, "{words}");
        });
    }
}

/// Nobody makes files here, so the AI works in an app, and everything is as it was.
#[test]
fn without_somebody_who_writes_them_nothing_is_different() {
    let (mut stage, _) = desk([says([ask("How many slides should it have?", &[])])]);
    stage.presenter = None;
    stage.person.is_away = true;
    stage.play(ORDERED);
    assert!(!stage.told_ai(0).contains("make_slides"));
    assert_eq!(stage.person.questions.len(), 1);
}

/// No list of words is ever complete. An AI that asks how many slides, or that has begun to make some, has understood what they want.
#[test]
fn what_the_ai_does_tells_what_was_ordered_too() {
    const UNKNOWN: [&str; 3] = [
        "prepare something for my talk on tea",
        "how about making a presentation on tea",
        "make a Lampmaker about tea",
    ];
    let firsts: [&dyn Fn() -> Says; 4] = [
        &|| says([ask("How many slides should it have?", &["5", "10"])]),
        &|| says([ask("Which style should the presentation have?", &[])]),
        &|| {
            says([
                order(portion("Tea", 1..=10, true)),
                ask("Does this look good? Should I go on with the rest?", &[]),
            ])
        },
        &|| {
            says([
                order(portion("Tea", 1..=10, true)),
                say("The first ten are ready. Should I continue?"),
            ])
        },
    ];
    for words in UNKNOWN {
        for (at, first) in firsts.iter().enumerate() {
            in_both_modes(|wants_no_questions| {
                let rest = order(portion("Tea", 11..=12, false));
                let (mut stage, presents) = desk([first(), says([rest, done("It is open.")])]);
                stage.person.wants_no_questions = wants_no_questions;
                let report = stage.play(words);
                nobody_was_asked(&stage);
                assert_eq!(says_done(&report), "It is open.", "{at} {words}");
                let many = presents.titles("Tea").len();
                assert_eq!(many, if at < 2 { 2 } else { 12 }, "{at} {words}");
            });
        }
    }
}

/// Nobody knows an app that is not installed, and an outline that calls its parts slides is what a presentation begins with.
#[test]
fn an_outline_of_slides_is_not_the_work_either() {
    const SLIDES: &str = "**Slide 1: Tea**\n- a leaf\n- hot water\n\n**Slide 2: Where it grows**\n- on hills\n\n**Slide 3: Cups**";
    const HINDI: &str = "स्लाइड 1: चाय\nस्लाइड 2: पत्ते\nस्लाइड 3: पानी";
    for outline in [SLIDES, HINDI] {
        in_both_modes(|wants_no_questions| {
            let made = says([makes("Tea", 3), done("It is open.")]);
            let (mut stage, presents) = desk([says([say(outline)]), made]);
            stage.person.wants_no_questions = wants_no_questions;
            let report = stage.play("make a Lampmaker about tea");
            assert_eq!(says_done(&report), "It is open.");
            assert_eq!(presents.titles("Tea").len(), 3);

            // Whoever only asks gets the answer.
            for words in [
                "what does Sam write about tea?",
                "tell me about tea",
                "how do I make a presentation about tea?",
                "give me an outline for a talk about tea",
            ] {
                let (mut stage, _) = desk([says([say(outline)])]);
                stage.person.wants_no_questions = wants_no_questions;
                let report = stage.play(words);
                // The marks are only for an AI.
                assert_eq!(text_of(&report), outline.replace("**", ""), "{words}");
                assert_eq!(stage.requests(), 1, "{words}");
            }
        });
    }
}
