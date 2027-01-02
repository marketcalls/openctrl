//! What becomes of an order after each answer to the question of safe mode, and the same with a task that openctrl has saved.

use super::computer::page;
use super::modes::{DONE, Story};
use super::orders::{Do, Order, book, mails};
use openctrl_core::ai::Step;
use openctrl_core::{Mode, Wish};
use openctrl_ui::Stage;

fn mail() -> Order {
    mails().remove(0)
}

const SEND: &str = "Press Send";

/// The AI hears it and does what is left.
#[test]
fn a_no_leaves_out_only_this_step() {
    let order = Order {
        replies: vec![
            vec![
                Do::Write("To", "Mara"),
                Do::Write("Message", "See you at five"),
                Do::Press("Send"),
            ],
            vec![Do::Write("Subject", "Not sent yet")],
        ],
        ..mail()
    };
    let mut story = Story::spoken(Mode::Safe, &order);
    story.asks();
    story.says("no");
    let end = story.ends();
    assert!(end.starts_with(DONE), "{end}");
    let inputs = story.computer.inputs();
    assert!(!inputs.iter().any(|it| it == SEND), "{inputs:?}");
    assert_eq!(inputs.last().unwrap(), "Write Not sent yet into Subject");
    assert_eq!(story.stage.waited_for().len(), 1);
    let heard = story.tools.0.heard.lock().unwrap().join("\n");
    assert!(heard.contains("The person said no"), "{heard}");
}

#[test]
fn stop_ends_it_while_it_asks() {
    let mut story = Story::spoken(Mode::Safe, &mail());
    story.asks();
    story.says("stop");
    assert_eq!(story.ends(), "Stopped");
    assert_eq!(story.computer.presses("Send"), 0);
}

/// None of that can be a yes, and the question waits on.
#[test]
fn what_can_mean_something_else_sends_nothing() {
    let mut story = Story::spoken(Mode::Safe, &mail());
    story.asks();
    for words in ["okay", "ठीक है", "wait", "YOLO mode"] {
        story.says(words);
        assert!(story.stage.question().is_some(), "{words}");
        assert_eq!(story.computer.presses("Send"), 0, "{words}");
    }
    // It comes back with a line about the mode, and that can take a moment.
    story.stage.until("it says which mode is on", |stage| {
        let question = stage.question();
        question.is_some_and(|it| it.about.starts_with("YOLO mode is on"))
    });
    story.says("yes");
    assert_eq!(story.ends(), DONE);
    assert_eq!(story.computer.presses("Send"), 1);
}

/// They want it another way, so the AI writes it anew, and that is asked about again.
#[test]
fn a_wish_instead_of_an_answer_changes_what_is_sent() {
    let first = mail().replies.remove(0);
    let six = vec![
        Do::Write("Message", "We meet on Friday at six."),
        Do::Press("Send"),
    ];
    let order = Order {
        replies: vec![first, six],
        ..mail()
    };
    let mut story = Story::spoken(Mode::Safe, &order);
    story.asks();
    story.says("write at six instead");
    assert_eq!(story.asks(), "Send this message to Mara?");
    let about = story.stage.question().unwrap().about;
    assert!(
        about.contains("at six") && !about.contains("at five"),
        "{about}"
    );
    assert_eq!(story.computer.presses("Send"), 0);
    story.says("yes");
    assert_eq!(story.ends(), DONE);
    assert_eq!(story.computer.presses("Send"), 1);
}

/// They press it themselves and then say yes all the same. Nobody gets it twice.
#[test]
fn who_presses_the_button_themselves_sends_it_once() {
    let order = mail();
    let mut story = Story::spoken(Mode::Safe, &order);
    // The AI hears that the step did not work, looks, and says once more that nothing is left.
    let again = Ok(vec![Step::Done(DONE.into())]);
    story.tools.0.replies.lock().unwrap().push_back(again);
    story.asks();
    story.computer.person_presses("Send");
    story.says("yes");
    let end = story.ends();
    assert!(end.starts_with(DONE), "{end}");
    assert_eq!(story.computer.presses("Send"), 0);
    assert_eq!(story.computer.front(), "Inbox");
}

/// The second time openctrl does it from memory. No AI, and the same question as the first time.
#[test]
fn a_saved_task_that_sends_is_asked_about_in_safe_mode_only() {
    for mode in Mode::ALL {
        let hello = vec![
            Do::Write("To", "Mara"),
            Do::Write("Message", "hello"),
            Do::Press("Send"),
        ];
        let order = Order {
            wish: Wish::spoken("Send hello to Mara.", None),
            replies: vec![hello],
            ..mail()
        };
        let mut story = Story::spoken(Mode::Yolo, &order);
        assert_eq!(story.ends(), DONE);
        story.says_again(&order);
        assert_eq!(story.ends(), DONE);
        let asked = *story.tools.0.asked.lock().unwrap();
        *story.tools.0.no_questions.lock().unwrap() = mode == Mode::Yolo;
        story.says_again(&order);
        if mode == Mode::Safe {
            assert_eq!(story.asks(), "Send this message to Mara?");
            assert_eq!(story.computer.presses("Send"), 2, "not yet");
            story.says("yes");
        }
        let computer = story.computer.clone();
        let is_sent = |_: &mut Stage| computer.presses("Send") == 3;
        story.stage.until("it was sent once more", is_sent);
        story.ends();
        let questions = usize::from(mode == Mode::Safe);
        assert_eq!(story.stage.waited_for().len(), questions, "{mode:?}");
        assert_eq!(
            *story.tools.0.asked.lock().unwrap(),
            asked,
            "{mode:?}: no AI"
        );
    }
}

/// A coding agent has worked while the person was elsewhere. That window is the one they want to see, too.
#[test]
fn show_it_brings_back_the_window_of_a_coding_agent() {
    let order = mail();
    let mut story = Story::new(Mode::Yolo, &order);
    for call in [None, Some(&order.replies[0])] {
        let call = match call {
            None => story.looks(),
            Some(steps) => story.gives(steps),
        };
        story.stage.until("it is done", |_| call.is_finished());
        assert!(!call.join().unwrap().failed);
    }
    let is_over = |stage: &mut Stage| stage.steps() == Some((4, 4));
    story.stage.until("the bar shows the end", is_over);
    story.computer.person_opens(page("Notes", "Recipes"));
    story.says("show it");
    let computer = story.computer.clone();
    story
        .stage
        .until("the window comes", |_| computer.front() == "Inbox");
}

/// Long after the order the person is in another window.
#[test]
fn show_it_brings_back_the_window_of_the_order() {
    for words in ["show it", "दिखाओ", "காட்டு", ""] {
        let order = book();
        let mut story = Story::spoken(Mode::Yolo, &order);
        assert_eq!(story.ends(), DONE);
        story.computer.person_opens(page("Notes", "Recipes"));
        match words {
            "" => story.stage.clicks_in_bar("Show it"),
            words => story.stage.hears(Wish::spoken(words, None)),
        }
        let computer = story.computer.clone();
        story
            .stage
            .until("the window comes", |_| computer.front() == "Thank you");
        let inputs = story.computer.inputs();
        assert_eq!(inputs.len(), order.inputs(), "it only shows it");
        // What they can take back is still the order, and not that it was shown. They may say it before the bar says "Here it is".
        story.says("undo that");
        let tools = story.tools.clone();
        let told = || tools.0.told.lock().unwrap().last().cloned();
        story.stage.until("the AI hears it", |_| {
            told().is_some_and(|told| told.contains("undo that"))
        });
        let told = told().unwrap();
        let is_about_it = told.contains(&order.wish.words) && !told.contains("show it");
        assert!(is_about_it, "{words}: {told}");
    }
}
