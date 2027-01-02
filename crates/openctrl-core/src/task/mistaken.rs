//! What openctrl could take for something else: a clock for a success, a promise for an answer, a second sending for the first.

use super::fake::*;
use super::real::real;
use super::stage::{Stage, stage};
use super::*;
use crate::ai::Step;
use crate::screen::{ControlId, Role};

fn page() -> Vec<Pane> {
    let next = pane(3, "Notes", "Second", vec![field("Title", "")]);
    vec![pane(
        2,
        "Notes",
        "First",
        vec![
            button("Next", Effect::Open(Box::new(next))),
            button("Light", Effect::Switch),
            button("Broken", Effect::Nothing),
            field("Body", ""),
        ],
    )]
}

fn say(words: &str) -> Cue {
    step(Step::Say(words.into()))
}

fn ask(question: &str) -> Cue {
    step(Step::Ask(question.into(), vec![]))
}

fn done_with(words: &str) -> Outcome {
    Outcome::Done(words.into())
}

fn answered(words: &str) -> Outcome {
    Outcome::Said(words.into())
}

// What moves by itself

/// A player that goes on by a second with each step, with a slider that shows the same. More looks take no more time here, and a clock
/// that ran ahead of the time would be none.
fn with_player(stage: &mut Stage) {
    let mut world = stage.world.borrow_mut();
    world.front_mut().things.push(text("Playing 0:00"));
    let mut slider = thing(Role::Slider, "Position", Effect::Nothing);
    slider.control.value = Some("0".into());
    world.front_mut().things.push(slider);
    let mut seconds = 0;
    world.chaos = Some(Box::new(move |moment, world| {
        if moment != Moment::Settle {
            return;
        }
        seconds += 1;
        for thing in &mut world.front_mut().things {
            let control = &mut thing.control;
            if control.name.starts_with("Playing") {
                control.name = format!("Playing {}:{:02}", seconds / 60, seconds % 60);
            } else if control.role == Role::Slider {
                control.value = Some(seconds.to_string());
            }
        }
    }));
}

#[test]
fn a_clock_is_no_sign_that_it_worked() {
    let on = || done("The light is on.");
    let replies = [says([press("Broken"), on()]), says([press("Light"), on()])];
    let mut stage = stage(page(), replies);
    with_player(&mut stage);
    let report = stage.play("light");
    assert_eq!(stage.value("Light"), "on");
    assert_eq!(report.outcome, done_with("The light is on."));
}

#[test]
fn a_clock_does_not_keep_a_stuck_task_alive() {
    let mut stage = stage(page(), []);
    stage.ai.otherwise = Some(Box::new(|_| says([press("Broken")])));
    with_player(&mut stage);
    let report = stage.play("light");
    assert!(
        matches!(report.outcome, Outcome::Stuck(_)),
        "{:?}",
        report.outcome
    );
    assert_eq!(report.turns, 6);
}

/// Only what a clock moves along with it does not count. This slider was moved on purpose.
#[test]
fn a_slider_that_was_moved_counts_beside_a_clock() {
    let louder = on("Volume", |id| Action::SetValue(id, "80".into()));
    let mut stage = stage(page(), [says([louder, done("Louder.")])]);
    with_player(&mut stage);
    let mut volume = thing(Role::Slider, "Volume", Effect::Nothing);
    volume.control.value = Some("30".into());
    stage.world.borrow_mut().front_mut().things.push(volume);
    let report = stage.play("louder");
    assert_eq!(report.outcome, done_with("Louder."));
    assert_eq!(report.turns, 1);
}

// Promises

#[test]
fn an_ai_can_announce_more_than_once() {
    let replies = [
        says([say("Let me turn on the light.")]),
        says([press("Light")]),
        says([say("Now I will turn the page.")]),
        says([press("Next"), done("Turned.")]),
    ];
    let mut stage = stage(page(), replies);
    assert_eq!(stage.play("light, next").outcome, done_with("Turned."));
}

#[test]
fn an_announcement_in_another_language_is_no_answer() {
    for announced in [
        "अब मैं पेज पलटता हूँ।",
        "இப்போது நான் பக்கத்தைத் திருப்புகிறேன்.",
        "ఇప్పుడు నేను పేజీ తిప్పుతాను.",
    ] {
        let replies = [
            says([press("Light")]),
            says([say(announced)]),
            says([press("Next"), done("Turned.")]),
        ];
        let mut stage = stage(page(), replies);
        let report = stage.play("light, next");
        assert_eq!(report.outcome, done_with("Turned."), "{announced}");
    }
}

#[test]
fn an_offer_at_the_end_of_an_answer_costs_no_second_request() {
    let words = "The meeting is at three. Let me know if you want it in your calendar.";
    let mut stage = stage(page(), [says([say(words)])]);
    let report = stage.play("when is the meeting");
    assert_eq!(report.outcome, answered(words));
    assert_eq!(report.turns, 1);
}

#[test]
fn a_promise_before_a_step_is_no_part_of_the_answer() {
    let replies = [
        says([say("I will look that up."), press("Next")]),
        says([say("It is 31 degrees in Chennai.")]),
    ];
    let mut stage = stage(page(), replies);
    let report = stage.play("how warm is it");
    assert_eq!(report.outcome, answered("It is 31 degrees in Chennai."));
}

/// What it found out on the way stays, also in the same breath as a promise.
#[test]
fn an_answer_before_a_step_stays() {
    let found = "The meeting is at three.";
    let replies = [
        says([
            say(&format!("{found} Now I will turn on the light.")),
            press("Light"),
        ]),
        says([done("The light is on.")]),
    ];
    let mut stage = stage(page(), replies);
    let report = stage.play("when is the meeting, and light");
    let both = format!("{found}\nThe light is on.");
    assert_eq!(report.outcome, done_with(&both));
}

#[test]
fn a_promise_does_not_hide_that_nothing_was_done() {
    let on = || done("The light is on.");
    let replies = [
        says([say("I will turn it on."), on()]),
        says([press("Light"), on()]),
    ];
    let mut stage = stage(page(), replies);
    assert_eq!(stage.play("light").outcome, done_with("The light is on."));
    assert_eq!(stage.value("Light"), "on");
}

// Questions

/// "Yes" then goes on with what the AI had offered. It may offer it only if it insists, after it was told to decide for itself.
#[test]
fn what_the_ai_asks_at_the_end_is_a_question() {
    let asks = |mut stage: Stage| End::from(&stage.play("call Sam")).asks();
    let before_a_done = || {
        says([
            press("Light"),
            say("Shall I turn the page, too?"),
            done("The light is on."),
        ])
    };
    assert!(asks(stage(page(), [before_a_done(), before_a_done()])));
    for question in [
        "There is no Sam in this list. Shall I look in the contacts?",
        "There are two. Shall I open the first one? Just say yes.",
        "Shall I write \u{201c}Is Sam there?\u{201d}",
        "کیا میں اسے کھولوں؟",
    ] {
        let insists = || says([say(question)]);
        assert!(asks(stage(page(), [insists(), insists()])), "{question}");
    }
    for answer in [
        "It is 31.5 degrees.",
        "Sam asked: who? That was at ten. I found no more. It is all.",
    ] {
        assert!(!asks(stage(page(), [says([say(answer)])])), "{answer}");
    }
}

#[test]
fn a_question_shows_the_answer_that_came_with_it() {
    let list = "Two mails are new: one from Sam, one from Kim.";
    let replies = [
        says([say(list), ask("Which one shall I answer?")]),
        says([press("Light"), done("Answered.")]),
    ];
    let mut stage = stage(page(), replies);
    stage.person.answers = ["Sam".into()].into();
    let report = stage.play("read me my new mail");
    assert_eq!(stage.person.abouts, [list]);
    // The person has seen it.
    assert_eq!(report.outcome, done_with("Answered."));
}

#[test]
fn a_question_about_a_second_sending_says_so() {
    let send = |text: &'static str| says([fill("Message", text), press("Send")]);
    let replies = [send("hi"), send("hi"), says([done("Sent.")])];
    let mut stage = stage(vec![chat()], replies);
    stage.person.yes = [true, true].into();
    stage.play("write to Sam");
    let again = &stage.person.again;
    assert_eq!(again.last(), Some(&true), "{again:?}");
    assert_eq!(again.iter().filter(|it| **it).count(), 1, "{again:?}");
}

/// The first one of this name only opened the dialog that has the other one.
#[test]
fn a_button_that_only_opened_something_was_no_first_time() {
    let people = vec![field("Add people", "Mara"), button("Share", Effect::Close)];
    let share = dialog(4, "Notes", "Share “Budget”", people);
    let first = button("Share", Effect::Open(Box::new(share)));
    let replies = [
        says([press("Share")]),
        says([press("Share")]),
        says([done("Done.")]),
    ];
    let mut stage = real(vec![pane(2, "Notes", "Budget", vec![first])], replies);
    stage.person.yes = [true].into();
    stage.play("share it with Mara");
    assert_eq!(stage.person.questions, ["Share?"]);
    assert_eq!(stage.person.again, [false]);
}

/// They stopped it before it was sent.
#[test]
fn what_was_never_sent_is_not_sent_again() {
    let send = |text: &'static str| says([fill("Message", text), press("Send")]);
    let mut stage = stage(vec![chat()], [send("hi"), send("hello")]);
    stage.person.in_question = [Some("no, write hello")].into();
    stage.play("write to Sam");
    assert!(stage.person.again.len() > 1);
    assert!(stage.person.again.iter().all(|again| !again));
}

// Words that are lost

#[test]
fn whoever_helps_while_openctrl_gives_up_is_heard() {
    let mut stage = stage(page(), []);
    let count = std::cell::Cell::new(0);
    stage.ai.otherwise = Some(Box::new(move |_| {
        count.set(count.get() + 1);
        if count.get() <= 3 {
            says([press("Broken")])
        } else {
            says([press("Light"), done("On.")])
        }
    }));
    let help = "try the button below";
    stage.person.in_pause.push_back(help.into());
    stage.after(5, Moment::Look, |world| world.signal.pause());
    assert_eq!(stage.play("light").outcome, done_with("On."));
    let asked = stage.ai.asked.borrow();
    assert!(asked.iter().any(|request| request.contains(help)));
}

/// The step fails for the second time, and that is the end of a task. Unless somebody knows better.
#[test]
fn whoever_helps_after_the_last_failure_is_heard() {
    let replies = [
        says([press("Nowhere")]),
        says([press("Nowhere")]),
        says([press("Light"), done("On.")]),
    ];
    let mut stage = stage(page(), replies);
    // Each turn asks for new words twice, and then the step has failed.
    let mut adds = vec![vec![]; 4];
    adds.push(vec!["the one that says light".into()]);
    stage.person.adds = adds.into();
    assert_eq!(stage.play("light").outcome, done_with("On."));
}

#[test]
fn the_last_steps_reach_the_next_command() {
    let mut stage = stage(page(), [says([press("Nowhere")]), says([press("Nowhere")])]);
    let mut report = stage.play("answer Sam with the budget, then archive it");
    let long = |at: u32| format!("Pressing the button number {at} of this very long web page");
    let mut did: Vec<_> = (1..40).map(long).collect();
    did.push("Pressing Send to Sam and three other people".into());
    report.so_far.did = did;
    report.so_far.found_out = Some("The meeting is at three.".into());
    let before = Earlier {
        wish: "answer Sam with the budget, then archive it".into(),
        end: End::from(&report),
        ago: Duration::ZERO,
    };
    let mut next = super::stage::stage(page(), [says([press("Light"), done("On.")])]);
    let told = Told {
        words: Some("try again".into()),
        ..Told::default()
    };
    next.with(|worker| worker.go_on(Rest::new(told).after(vec![before])));
    let request = next.told_ai(0);
    for part in ["Pressing Send to Sam", "The meeting is at three."] {
        assert!(request.contains(part), "{part} is missing in:\n{request}");
    }
    assert!(!request.contains("button number 1 of"), "{request}");
}

// Progress

#[test]
fn what_openctrl_left_out_is_new_when_it_is_read_again() {
    let names = ["One", "Two", "Three", "Four"];
    let long = |name: &str| format!("{name} ") + &"These words fill the page. ".repeat(150);
    let mut things: Vec<_> = names.iter().map(|name| field(name, &long(name))).collect();
    things.push(button("Light", Effect::Switch));
    let mut stage = stage(vec![pane(2, "Notes", "First", things)], []);
    let count = std::cell::Cell::new(0);
    stage.ai.otherwise = Some(Box::new(move |_| {
        count.set(count.get() + 1);
        match count.get() {
            at @ 1..=8 => says([on(names[(at - 1) % 4], Action::ReadText)]),
            _ => says([press("Light"), done("Compared.")]),
        }
    }));
    stage.ai.reads_at_most.set(32_000);
    let report = stage.play("compare the four texts");
    assert_eq!(report.outcome, done_with("Compared."));
}

#[test]
fn to_copy_through_the_menu_or_with_a_button_counts() {
    let menu = |item: &str| {
        let names = vec!["Edit".to_owned(), item.to_owned()];
        step(Step::Do(Action::Menu(names)))
    };
    let mut things = page().remove(0);
    things.things.push(button("Copy link", Effect::Nothing));
    let copies = [menu("Copy"), menu("Save"), press("Copy link")];
    for copy in copies {
        let mut stage = stage(vec![things.clone()], [says([copy, done("Ready.")])]);
        let report = stage.play("copy this, or save it");
        assert_eq!(report.outcome, done_with("Ready."));
        assert_eq!(report.turns, 1);
    }
}

/// Steps worked in between.
#[test]
fn two_wrong_numbers_are_two_mistakes() {
    let nowhere = |number| step(Step::Do(Action::Press(ControlId(number))));
    let replies = [
        says([nowhere(7_777)]),
        says([press("Light")]),
        says([nowhere(8_888)]),
        says([press("Light"), done("Off.")]),
    ];
    let mut stage = stage(page(), replies);
    assert_eq!(stage.play("light").outcome, done_with("Off."));
}
