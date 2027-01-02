//! What the AI hears during a task when it decides alone, word by word. Both ways are promises: "AI only" is what most people have,
//! and "AI only, as before" is for whoever wants version 0.3 back. What is built for the other three ways must not get into them.

use super::fake::*;
use super::rules::{RULES, rules_for};
use super::stage::stage;
use crate::ai::Step;
use crate::decisions::Deciding;

/// Written down before there was a choice. The release has the same words, but for the look at a page that nobody has seen, and for the
/// advice to try another way: since then, no number of turns ends a task that leads nowhere.
const TOLD: &str = include_str!("word_by_word/told.txt");

fn page() -> Vec<Pane> {
    let things = vec![field("Title", ""), button("Back", Effect::Nothing)];
    let next = Effect::Open(Box::new(pane(3, "Notes", "Second", things)));
    let things = vec![
        button("Next", next),
        button("Light", Effect::Switch),
        button("Broken", Effect::Nothing),
        field("Name", ""),
    ];
    vec![pane(2, "Notes", "First", things)]
}

/// All requests of some tasks: several steps and pages, a step that does nothing, an end that comes too early, an answer, and a
/// reply that breaks off.
fn told(decides: Deciding) -> String {
    let stories = [
        (
            "name the second page plan",
            says([press("Light"), press("Next")]),
            says([fill("Title", "plan"), done("Named.")]),
        ),
        (
            "press broken",
            says([press("Broken"), done("Pressed.")]),
            says([done("It does nothing.")]),
        ),
        (
            "take the next page and then tell me",
            says([press("Next"), done("It is open.")]),
            says([done("It is the second one.")]),
        ),
        (
            "what stands here",
            says([step(Step::Say("Two buttons.".into())), done("Told.")]),
            says([]),
        ),
        (
            "write hi into the name and press light",
            breaks_off([fill("Name", "hi")]),
            says([press("Light"), done("Both done.")]),
        ),
    ];
    let mut all = String::new();
    for (words, first, then) in stories {
        let mut stage = stage(page(), [first, then]);
        stage.computer.decides = decides;
        stage.play(words);
        all += &format!("==== {words}\n");
        for request in 0..stage.requests() {
            let text = stage.told_ai(request);
            let rules = rules_for(decides, true, false);
            let text = match request {
                0 => text.strip_prefix(&*rules).expect("the rules come first"),
                _ => &text,
            };
            all += &format!("---- request {}\n{}\n", request + 1, text.trim());
        }
    }
    all
}

#[test]
fn the_ai_alone_hears_what_it_heard_before_there_was_a_choice() {
    for decides in [Deciding::AiOnly, Deciding::AiOnlyAsBefore] {
        assert_eq!(told(decides), TOLD, "{decides:?}");
    }
}

/// An AI beside a decision model works as it does alone, and is told nothing of it before something was pressed.
#[test]
fn the_rules_are_the_same_in_every_way_but_as_before() {
    for decides in Deciding::ALL {
        let is_same = rules_for(decides, true, false) == RULES;
        assert_eq!(is_same, decides != Deciding::AiOnlyAsBefore, "{decides:?}");
    }
}
