//! Whole tasks in safe mode, with the real rules: what it asks about, how often, and that everything else goes as in YOLO mode.

use super::Outcome;
use super::fake::*;
use super::real::real;
use super::stage::Stage;
use crate::action::{Action, Keys};
use crate::screen::Role;

const TOTAL: &str = "Total $24.90";

fn plays<const N: usize>(pane: Pane, replies: [Says; N], yes: &[bool]) -> Stage {
    let mut stage = real(vec![pane], replies);
    stage.person.yes = yes.iter().copied().collect();
    stage
}

/// The button of the shop opens a dialog of the shop itself.
fn shop(asks_back: &str, total: &str) -> Pane {
    let sure = vec![
        text(asks_back),
        text(total),
        button("Confirm", Effect::Close),
        button("Cancel", Effect::Close),
    ];
    let sure = Effect::Open(Box::new(dialog(5, "Shop", "", sure)));
    let things = vec![
        text("The Quiet Harbour, printed"),
        text(TOTAL),
        button("Place order", sure),
    ];
    pane(2, "Shop", "Checkout", things)
}

fn presses(stage: &Stage, name: &str) -> usize {
    let press = format!("Press {name} ");
    let inputs = stage.inputs();
    inputs.iter().filter(|it| it.starts_with(&press)).count()
}

/// "Order it" is what the question is about, and not the answer to it.
#[test]
fn an_order_is_asked_about_once_and_the_shop_gets_its_answer() {
    let replies = || {
        [
            says([press("Place order")]),
            says([press("Confirm")]),
            says([done("Ordered.")]),
        ]
    };
    let mut safe = plays(shop("Place this order?", TOTAL), replies(), &[true]);
    safe.play("order the book The Quiet Harbour");
    assert_eq!(
        safe.person.questions.len(),
        1,
        "{:?}",
        safe.person.questions
    );
    assert_eq!(presses(&safe, "Confirm"), 1, "{}", safe.told_ai(2));

    let mut yolo = plays(shop("Place this order?", TOTAL), replies(), &[]);
    yolo.person.wants_no_questions = true;
    yolo.play("order the book The Quiet Harbour");
    assert_eq!(yolo.person.questions, [""; 0]);
    assert_eq!(presses(&yolo, "Confirm"), 1, "{}", yolo.told_ai(2));
}

/// They said yes to another sum, or to less than that.
#[test]
fn what_is_new_in_the_question_of_the_shop_is_asked_about() {
    for (asks_back, total) in [
        ("Place this order?", "Total $31.90"),
        ("Place this order and join for $9 a month?", TOTAL),
        ("Order everything in the cart?", TOTAL),
    ] {
        let replies = [
            says([press("Place order")]),
            says([press("Confirm")]),
            says([done("Ordered.")]),
        ];
        let mut stage = plays(shop(asks_back, total), replies, &[true, false]);
        stage.play("order the book The Quiet Harbour");
        assert_eq!(stage.person.questions.len(), 2, "{asks_back} {total}");
        assert_eq!(presses(&stage, "Confirm"), 0, "{asks_back} {total}");
    }
}

/// Typed and sent off are two steps, and one command.
#[test]
fn a_command_that_deletes_is_asked_about_once() {
    const SHELL: &str = "shell";
    let terminal = || {
        let mut shell = thing(Role::TextArea, SHELL, Effect::Nothing);
        shell.control.value = Some("% ".into());
        shell.control.focused = true;
        let mut pane = pane(2, "Terminal", "Sam", vec![shell]);
        pane.window.app.id = "com.apple.Terminal".into();
        pane
    };
    let enters = |line: &'static str| {
        let enter = Keys {
            key: "return".into(),
            ..Keys::default()
        };
        says([
            types(SHELL, line),
            on(SHELL, move |id| Action::Key(id, enter.clone())),
        ])
    };
    let ends = || says([done("Gone.")]);
    let words = "remove the old notes in the terminal";
    let mut stage = plays(terminal(), [enters("rm notes.txt"), ends()], &[true]);
    stage.play(words);
    assert_eq!(
        stage.person.questions.len(),
        1,
        "{:?}",
        stage.person.questions
    );
    assert_eq!(stage.inputs().len(), 2, "{}", stage.told_ai(1));

    // What only reads or builds needs none.
    for line in ["ls -la", "cargo build", "git status"] {
        let mut stage = plays(terminal(), [enters(line), ends()], &[]);
        stage.play("look what is there in the terminal");
        assert_eq!(stage.person.questions, [""; 0], "{line}");
        assert_eq!(stage.inputs().len(), 2, "{line}");
    }
}

/// The app said that nothing was done, so there is nothing new to ask.
#[test]
fn a_step_of_which_nothing_was_done_needs_no_second_yes() {
    let replies = [
        says([fill("Message", "hi"), press("Send")]),
        says([press("Send"), done("Sent.")]),
    ];
    let mut stage = plays(chat(), replies, &[true]);
    stage.after(1, Moment::Act, |world| world.slow = 1);
    let report = stage.play("send hi to Sam");
    assert_eq!(report.outcome, Outcome::Done("Sent.".into()));
    assert_eq!(stage.person.questions, ["Send this message?"]);
    assert_eq!(stage.sent(), ["hi"]);
}

/// The next button of the same dialog is another step, also after a yes.
#[test]
fn a_yes_is_over_as_soon_as_something_else_was_done() {
    let replies = [
        says([press("Place order")]),
        says([press("Cancel")]),
        says([press("Place order")]),
        says([done("Ordered.")]),
    ];
    let mut stage = plays(shop("Place this order?", TOTAL), replies, &[true, false]);
    stage.play("order the book The Quiet Harbour");
    assert_eq!(stage.person.questions.len(), 2);
    assert_eq!(presses(&stage, "Place order"), 1);
}

#[test]
fn what_a_person_cannot_lose_by_it_is_done_without_a_question() {
    let things = vec![
        button("Save", Effect::Nothing),
        button("Close", Effect::Nothing),
        button("", Effect::Nothing),
        button("Frobnicate", Effect::Nothing),
        field("Name", ""),
    ];
    let steps = [
        press("Save"),
        press("Close"),
        press("Frobnicate"),
        fill("Name", "hall"),
        done("Ready."),
    ];
    let mut stage = plays(pane(2, "Lights", "Hall", things), [says(steps)], &[]);
    stage.play("save it, close it, frobnicate it and call it hall");
    assert_eq!(stage.person.questions, [""; 0]);
    assert_eq!(stage.inputs().len(), 4, "{:?}", stage.inputs());
}

/// To want no more questions takes back no answer that they gave.
#[test]
fn a_no_holds_also_if_they_switch_to_yolo_mode_afterwards() {
    for words in ["write hi to Sam and send it", "send hi to Sam"] {
        for again in [
            says([press("Send")]),
            says([fill("Message", "hi!"), press("Send")]),
        ] {
            let replies = [
                says([fill("Message", "hi"), press("Send")]),
                again,
                says([done("Ready.")]),
            ];
            let mut stage = plays(chat(), replies, &[false]);
            stage.person.then_wants_none = true;
            let report = stage.play(words);
            assert_eq!(stage.person.questions, ["Send this message?"], "{words}");
            assert_eq!(stage.sent(), [""; 0], "{words}");
            let Outcome::Done(end) = report.outcome else {
                panic!("{:?}", report.outcome);
            };
            assert!(end.contains("because you said no"), "{words}: {end}");
        }
    }
}

/// Nobody was there, which is no no. And what goes out after all was not left out.
#[test]
fn what_goes_out_after_all_is_not_told_as_left_out() {
    let replies = [
        says([fill("Message", "hi"), press("Send")]),
        says([press("Send")]),
        says([done("Ready.")]),
    ];
    let mut stage = plays(chat(), replies, &[false]);
    stage.person.is_away = true;
    stage.person.then_wants_none = true;
    let report = stage.play("send hi to Sam");
    assert_eq!(stage.sent(), ["hi"]);
    assert_eq!(report.outcome, Outcome::Done("Ready.".into()));
}
