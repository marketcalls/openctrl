//! What a person reads and hears at the end: once, in their own language, and nothing that was meant for a program.

use super::fake::*;
use super::stage::stage;
use super::*;
use crate::ai::Step;

fn say(words: &str) -> Cue {
    step(Step::Say(words.into()))
}

fn ask(question: &str) -> Cue {
    step(Step::Ask(question.into(), vec![]))
}

fn page() -> Vec<Pane> {
    vec![pane(
        1,
        "First",
        "Page",
        vec![button("Light", Effect::Switch)],
    )]
}

#[test]
fn nobody_reads_the_same_twice() {
    let ends = |reply: Says| stage(page(), [reply]).play("what about the light").outcome;
    let light = || press("Light");
    let is_on = || say("The light is on now.");
    assert_eq!(
        ends(says([light(), is_on(), done("Light on")])),
        Outcome::Done("The light is on now.".into())
    );
    assert_eq!(
        ends(says([say("It is ten o'clock."), done("Told the time.")])),
        Outcome::Said("It is ten o'clock.".into())
    );
    // Something happened in between.
    assert_eq!(
        ends(says([is_on(), light(), done("It is off now.")])),
        Outcome::Done("The light is on now.\nIt is off now.".into())
    );
    assert_eq!(
        ends(says([light(), done("The light is on.")])),
        Outcome::Done("The light is on.".into())
    );
}

/// The last words can hold what the answer does not.
#[test]
fn nobody_misses_something_new_at_the_end() {
    for new in [
        "It is not sent.",
        "Which one do you want?",
        "It is saved. You have to type the password yourself.",
        "I took the kettle with the best reviews below the price that you named to me",
    ] {
        let mut stage = stage(
            page(),
            [says([say("There are two letters here."), done(new)])],
        );
        let both = format!("There are two letters here.\n{new}");
        assert_eq!(stage.play("read them").outcome, Outcome::Said(both));
    }
}

/// A bare yes is no answer that the last words could only repeat.
#[test]
fn a_short_answer_keeps_what_explains_it() {
    let mut stage = stage(page(), [says([say("Yes."), done("The shop is open.")])]);
    let outcome = stage.play("is the shop open").outcome;
    assert_eq!(outcome, Outcome::Said("Yes.\nThe shop is open.".into()));
}

/// A weak AI sometimes sends only a word like this. Nobody wants to hear it, and nothing has been done.
#[test]
fn the_name_of_a_step_said_twice_is_no_answer() {
    for piece in [say as fn(&str) -> Cue, done] {
        let replies = [
            says([piece("check check")]),
            says([press("Light"), done("On.")]),
        ];
        let mut stage = stage(page(), replies);
        let report = stage.play("switch on the light");
        assert_eq!(report.outcome, Outcome::Done("On.".into()));
        let told = stage.told_ai(1);
        assert!(told.contains("only a piece of a step"), "{told}");
    }
    let mut stage = stage(page(), [says([say("check check")])]);
    let report = stage.play("say check check");
    assert_eq!(report.outcome, Outcome::Said("check check".into()));
}

/// An AI that gets no answer likes to ask the same in other words. The person did not want to answer it the first time.
#[test]
fn nobody_is_asked_again_and_again() {
    let mut stage = stage(
        page(),
        [
            says([ask("Which light?")]),
            says([ask("Which light do you mean?")]),
            says([press("Light"), done("The first light is on.")]),
        ],
    );
    let report = stage.play("switch on the light");
    assert_eq!(
        report.outcome,
        Outcome::Done("The first light is on.".into())
    );
    assert_eq!(stage.person.questions, ["Which light?"]);
    for reply in [1, 2] {
        let told = stage.told_ai(reply);
        assert!(told.contains("what is most likely"), "{told}");
    }
}

#[test]
fn whoever_only_asks_ends_with_the_question() {
    let mut stage = stage(page(), []);
    stage.ai.otherwise = Some(Box::new(|_| says([ask("Which light?")])));
    let report = stage.play("switch on the light");
    assert_eq!(report.outcome, Outcome::Said("Which light?".into()));
    assert_eq!((report.turns, stage.person.questions.len()), (3, 1));
}

/// Whoever answers may be asked something else.
#[test]
fn after_an_answer_there_may_be_another_question() {
    let mut stage = stage(
        page(),
        [
            says([ask("Which light?")]),
            says([ask("In which room?")]),
            says([press("Light"), done("On.")]),
        ],
    );
    stage.person.answers = ["The first".into(), "The hall".into()].into();
    stage.play("switch on the light");
    assert_eq!(stage.person.questions, ["Which light?", "In which room?"]);
}

/// They are there again, and only did not want to answer that one.
#[test]
fn whoever_speaks_again_can_be_asked_again() {
    let mut stage = stage(
        page(),
        [
            says([ask("Which light?")]),
            says([press("Light"), ask("In which room?")]),
            says([ask("In which room?")]),
            says([done("On.")]),
        ],
    );
    stage.person.adds = [vec![], vec![], vec!["and be quick".into()]].into();
    stage.play("switch on the light");
    assert_eq!(stage.person.questions, ["Which light?", "In which room?"]);
}

#[test]
fn the_ai_hears_in_which_language_the_person_speaks() {
    let told = |words: &str| {
        let mut stage = stage(page(), [says([say("Seri.")])]);
        stage.play(words);
        stage.told_ai(0)
    };
    assert!(told("light podu").contains("I speak Tamil, in Latin letters"));
    assert!(!told("switch on the light").contains("I speak"));
}
