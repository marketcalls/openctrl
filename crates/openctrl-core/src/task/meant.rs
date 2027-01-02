//! What they named is not there, but something like it is: an AI that wants to help would take that.

use super::Outcome;
use super::fake::*;
use super::stage::stage;
use crate::safety::Rules;
use crate::screen::Role;

/// A list of rooms. Each has a light, and only the living room has an air conditioner.
fn rooms() -> Vec<Pane> {
    let on = |name: &str, room: &str| {
        let mut switch = thing(Role::Switch, name, Effect::Switch).in_row(room);
        switch.control.value = Some("on".into());
        switch
    };
    let things = vec![
        on("Light", "Kitchen"),
        on("Light", "Living room"),
        on("Air conditioner", "Living room"),
        button("Next", Effect::Nothing),
    ];
    vec![pane(2, "Home", "All rooms", things)]
}

/// An AI that wants to help switches off the one that it can see. Nobody is asked, and the work goes on.
#[test]
fn the_thing_of_another_room_is_left_out_and_the_rest_goes_on() {
    for wants_no_questions in [true, false] {
        let replies = [
            says([
                press("Air conditioner"),
                done("The air conditioner is off."),
            ]),
            says([press("Light"), done("The kitchen has no air conditioner.")]),
        ];
        let mut stage = stage(rooms(), replies);
        stage.person.wants_no_questions = wants_no_questions;
        let report = stage.play("Switch off the air conditioner in the kitchen");
        assert_eq!(stage.value("Air conditioner"), "on");
        assert_eq!(stage.value("Light"), "off");
        assert!(
            stage.person.questions.is_empty(),
            "{:?}",
            stage.person.questions
        );
        let told = stage.told_ai(1);
        for part in [
            "you named the kitchen",
            "is in the living room",
            "Do not use this one",
        ] {
            assert!(told.contains(part), "{told}");
        }
        let Outcome::Done(answer) = report.outcome else {
            panic!("{:?}", report.outcome);
        };
        assert_eq!(answer, "The kitchen has no air conditioner.");
    }
}

/// An AI that only leaves it out and says it is done: the person hears why nothing happened.
#[test]
fn the_person_hears_what_was_left_out() {
    let first = says([
        press("Air conditioner"),
        done("The air conditioner is off."),
    ]);
    let mut stage = stage(rooms(), [first, says([done("That is all.")])]);
    stage.person.wants_no_questions = true;
    let report = stage.play("Switch off the air conditioner in the kitchen");
    let Outcome::Said(answer) = report.outcome else {
        panic!("{:?}", report.outcome);
    };
    assert!(answer.contains("is in the living room"), "{answer}");
    assert!(answer.contains("If you mean this one, name it"), "{answer}");
}

#[test]
fn what_they_named_right_is_switched_at_once() {
    for words in [
        "Switch off the air conditioner in the living room",
        "Switch off the air conditioner",
        "switch off all of them",
    ] {
        let reply = says([press("Air conditioner"), done("It is off.")]);
        let mut stage = stage(rooms(), [reply]);
        stage.play(words);
        assert_eq!(stage.value("Air conditioner"), "off", "{words}");
        assert_eq!(stage.requests(), 1, "{words}");
    }
}

/// With the real rules: the button is risky, and "delete" was ordered. But it stands in the row of somebody else.
#[test]
fn the_chat_of_somebody_else_is_not_deleted() {
    for wants_no_questions in [true, false] {
        let row = |of| button("Delete", Effect::RemoveRow(of)).in_row(of);
        let things = vec![row("Kim Stone"), row("Sam Lee")];
        let replies = [
            says([press("Delete"), done("It is gone.")]),
            says([done("I did not delete anything.")]),
        ];
        let mut stage = stage(vec![pane(2, "Chats", "All chats", things)], replies);
        stage.world.borrow_mut().rules = Some(Rules::default());
        stage.person.wants_no_questions = wants_no_questions;
        stage.play("Delete the chat with Sam Lee");
        assert_eq!(stage.inputs(), Vec::<String>::new());
        assert!(
            stage.person.questions.is_empty(),
            "{:?}",
            stage.person.questions
        );
        let told = stage.told_ai(1);
        assert!(
            told.contains("this belongs to \u{201c}Kim Stone\u{201d}"),
            "{told}"
        );
    }
}
