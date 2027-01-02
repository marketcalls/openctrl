//! What is said, what the picture looks like then, and what the person hears.

use super::*;
use crate::bar::BarEvent;
use crate::place::Edge;
use std::cell::RefCell;
use std::rc::Rc;

/// The story that the whole version is for.
#[gpui::test]
fn from_taking_a_picture_to_closing_it(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    assert_eq!(story.did()[0], "keep", "before anything else");
    let front = cx.update(own::in_front).unwrap();
    assert_eq!(front.window_id(), Story::window(cx).window_id());
    assert_eq!(story.hears("put a red arrow on Save", cx), "");
    let Kind::Arrow { to, .. } = story.mark(1, cx).kind else {
        panic!("{:?}", story.marks(cx));
    };
    assert!(to.x > 290.0 && to.y > 250.0, "it points to the button");
    assert_eq!(story.mark(1, cx).style.color, Color::RED);
    assert_eq!(story.hears("write click here next to it", cx), "");
    assert_eq!(story.marks(cx)[1], "Text click here");
    assert_eq!(story.hears("hide the mail address", cx), "");
    assert_eq!(story.marks(cx).len(), 3);
    assert_eq!(story.hears("undo", cx), "");
    assert_eq!(story.marks(cx).len(), 2);
    story.hears("redo", cx);
    assert_eq!(story.marks(cx).len(), 3);
    assert_eq!(story.hears("copy it", cx), "Copied");
    assert!(story.did().contains(&"copy 400 x 300".into()));
    let says = story.hears("close it", cx);
    assert_eq!(says, "Closed. It is in your pictures");
    assert!(Story::windows(cx).is_empty());
    let did = story.did();
    assert!(did.iter().any(|it| it.ends_with("with 3 marks")), "{did:?}");
    assert_eq!(did.last().unwrap(), "rests", "the memory is free again");
    assert_eq!(
        *story.engine().submitted.borrow(),
        ["take a picture of this window"],
        "nothing of it was for the rest of openctrl"
    );
}

/// With the picture, and for it.
#[gpui::test]
fn what_was_said_with_taking_it_is_done_at_once(cx: &mut TestAppContext) {
    let story = Story::begins_with("put a red arrow on Save and copy it", cx);
    assert_eq!(story.marks(cx), ["Arrow Save"]);
    assert_eq!(story.lines(cx), "Copied");
    // Whatever it is, it is about the picture, so the AI hears what nobody else knows.
    let story_of_a_party = "make it look like an invitation";
    story.takes(story_of_a_party, cx);
    let orders = story.engine().orders.borrow();
    assert_eq!(orders.len(), 1);
    assert_eq!(orders[0].words, story_of_a_party);
}

#[gpui::test]
fn several_orders_in_one_sentence_are_one_step_back(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("put an arrow on Save and hide the price", cx);
    assert_eq!(story.marks(cx).len(), 2);
    story.hears("undo", cx);
    assert!(story.marks(cx).is_empty());
}

#[gpui::test]
fn typed_words_are_for_the_picture_too(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.desk.says("hide the price", cx);
    assert_eq!(story.marks(cx).len(), 1);
    story.desk.says("undo", cx);
    assert!(story.marks(cx).is_empty());
    assert_eq!(story.engine().submitted.borrow().len(), 1);
}

#[gpui::test]
fn what_is_not_about_the_picture_goes_its_ordinary_way(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    for words in ["open the calculator", "what is the weather like"] {
        story.desk.hears(words, cx);
        let submitted = story.engine().submitted.borrow();
        assert_eq!(submitted.last().unwrap(), words);
        drop(submitted);
        let scene = Scene::Done {
            progress: Progress::default(),
            text: "Done".into(),
            undo: None,
        };
        story.desk.engine_shows(scene, cx);
    }
    assert!(story.marks(cx).is_empty());
}

/// The person works in another app, and "undo" is for that one.
#[gpui::test]
fn behind_another_window_the_editor_hears_nothing(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    let other = cx.add_window(|_, _| gpui::Empty);
    other
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    story.hears("hide the mail address", cx);
    assert_eq!(story.marks(cx).len(), 1);
    let submitted = story.engine().submitted.borrow();
    assert_eq!(submitted.last().unwrap(), "hide the mail address");
}

/// Or the calculator would be open before the sentence is over.
#[gpui::test]
fn nothing_begins_while_an_order_is_spoken(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.engine().so_far.take();
    let half = |words: &str| {
        Moment::Listening(Listening {
            words: words.into(),
            ..Listening::default()
        })
    };
    let order = "open the calculator with a red arrow";
    for moment in [
        Moment::Starting,
        half("open the"),
        half("open the calculator"),
        Moment::Over(order.into()),
    ] {
        story.desk.overlay.update(cx, |overlay, cx| {
            overlay.hear(moment, cx);
        });
        cx.run_until_parked();
    }
    let so_far = story.engine().so_far.take();
    assert!(
        so_far.iter().all(|(words, _)| words.is_empty()),
        "{so_far:?}"
    );
}

#[gpui::test]
fn a_number_says_which_one_is_meant(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let says = story.hears("put an arrow on Book and hide the price", cx);
    assert_eq!(says, "Which one? Say its number.");
    assert!(story.marks(cx).is_empty());
    assert_eq!(story.hears("the second one", cx), "");
    assert_eq!(story.marks(cx).len(), 2, "and what was said after it");
    let Kind::Arrow { to, .. } = story.mark(1, cx).kind else {
        panic!("{:?}", story.marks(cx));
    };
    assert!(to.y > 150.0, "{to:?}");
    story.hears("undo", cx);
    assert!(story.marks(cx).is_empty(), "one sentence is one step");
    // Typed and clicked it is the same.
    story.hears("put an arrow on Book", cx);
    story.desk.says("1", cx);
    assert_eq!(story.marks(cx).len(), 1);
    story.hears("hide Book", cx);
    story.click("Number 2", cx);
    assert_eq!(story.marks(cx).len(), 2);
    assert_eq!(
        story.hears("put an arrow on Book", cx),
        "Which one? Say its number."
    );
    assert_eq!(story.hears("7", cx), "Choose a number from 1 to 2.");
    assert_eq!(story.hears("never mind", cx), "");
    assert!(!story.read(cx, PhotoWindow::asks));
    assert_eq!(story.marks(cx).len(), 2);
}

/// Nobody knows that as well as the editor, so no AI is asked.
#[gpui::test]
fn the_other_one_takes_the_place_of_the_wrong_one(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let arrow = |cx: &mut TestAppContext| {
        let Kind::Arrow { to, .. } = story.mark(1, cx).kind else {
            panic!("{:?}", story.marks(cx));
        };
        to.y
    };
    story.hears("put an arrow on Book", cx);
    story.hears("2", cx);
    let second = arrow(cx);
    assert_eq!(story.hears("no, the other one", cx), "");
    let first = arrow(cx);
    assert!(first < second - 50.0, "{first} {second}");
    assert_eq!(story.marks(cx).len(), 1, "the wrong one is gone");
    story.hears("the other one", cx);
    assert_eq!(arrow(cx), second);
    story.hears("undo", cx);
    assert!(story.marks(cx).is_empty());
    // By now it could be any.
    for words in ["no, the other one", "I meant the other one"] {
        let says = story.hears(words, cx);
        assert!(says.contains("show the numbers"), "{says}");
    }
    story.hears("put an arrow on Book", cx);
    assert_eq!(
        story.hears("the other one", cx),
        "Which one? Say its number."
    );
    assert!(story.engine().orders.borrow().is_empty());
}

/// Mara got it already, and the rest of the sentence was right.
#[gpui::test]
fn the_other_one_sends_nothing_twice(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let words = "hide the price and put an arrow on Book and send it to Mara";
    story.hears(words, cx);
    story.hears("2", cx);
    assert_eq!(story.engine().sent.take().len(), 1);
    let before = story.sheet(cx).marks.clone();
    assert_eq!(story.hears("no, the other one", cx), "");
    let now = story.sheet(cx).marks.clone();
    assert_eq!(now.len(), before.len());
    assert_ne!(now, before);
    assert!(story.engine().sent.borrow().is_empty());
    story.hears("undo", cx);
    assert!(story.marks(cx).is_empty(), "it is one step back");
}

#[gpui::test]
fn half_a_sentence_waits_for_the_rest(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let says = story.hears("put an", cx);
    assert!(says.contains("Put what"), "{says}");
    story.hears("arrow on Save", cx);
    assert_eq!(story.marks(cx), ["Arrow Save"]);
    let says = story.hears("make it...", cx);
    assert!(says.contains("how"), "{says}");
    story.hears("blue", cx);
    assert!(story.engine().orders.borrow().is_empty());
    // Something else is a sentence of its own.
    story.hears("put an", cx);
    story.hears("undo", cx);
    story.hears("undo", cx);
    assert!(story.marks(cx).is_empty());
}

#[gpui::test]
fn whoever_names_something_that_is_not_there_can_show_the_place(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let says = story.hears("put a red arrow on Order", cx);
    assert!(says.contains("I see no Order in this picture"), "{says}");
    assert!(says.contains("show the numbers"), "{says}");
    assert_eq!(story.hears("on Save", cx), "");
    assert_eq!(story.marks(cx), ["Arrow Save"]);
    story.hears("undo", cx);
    story.hears("put a red arrow on Order", cx);
    let says = story.hears("show the numbers", cx);
    assert!(says.contains("number"), "{says}");
    assert!(story.read(cx, PhotoWindow::asks));
    story.hears("three", cx);
    let Kind::Arrow { to, .. } = story.mark(1, cx).kind else {
        panic!("{:?}", story.marks(cx));
    };
    assert!(to.x < 110.0 && to.y > 90.0 && to.y < 130.0, "{to:?}");
}

#[gpui::test]
fn the_ai_helps_with_the_rest(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    let words = "make the whole thing look more friendly";
    story.hears(words, cx);
    {
        let orders = story.engine().orders.borrow();
        let asked = orders.last().unwrap();
        assert_eq!(asked.words, words);
        assert_eq!(asked.marks, ["Hide Black out"]);
        assert!(asked.things.contains(&"Save".to_string()));
        assert!(
            !asked.things.contains(&"Price".to_string()),
            "hidden means gone"
        );
    }
    story
        .desk
        .engine_shows(Scene::Working(Progress::default()), cx);
    assert!(matches!(story.desk.shown(cx), Some(Scene::Working(_))));
    let answer = |text: &str| Scene::Studio(ForStudio::Orders(text.into()));
    story
        .desk
        .engine_shows(answer("put a green arrow on Save"), cx);
    assert_eq!(story.marks(cx), ["Hide Black out", "Arrow Save"]);
    // Nobody but the person decides what happens with the picture.
    for text in ["save it", "print it", "close it", "send it"] {
        story.hears(words, cx);
        story.desk.engine_shows(answer(text), cx);
        assert!(!story.lines(cx).is_empty(), "{text}");
    }
    assert!(story.engine().inserted.borrow().is_empty());
    let did = story.did();
    let leaves = |it: &String| it.starts_with("save") || it.starts_with("print");
    assert!(!did.iter().any(leaves), "{did:?}");
}

/// Only the AI can tell what "explain" is about. The person need not say it once more after they closed the editor.
#[gpui::test]
fn what_is_not_about_the_picture_goes_its_way(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let elsewhere = || Scene::Studio(ForStudio::Orders("elsewhere".into()));
    story.engine().submitted.take();
    story.hears("explain what a mortgage is", cx);
    assert_eq!(story.engine().orders.borrow().len(), 1);
    story.desk.engine_shows(elsewhere(), cx);
    let submitted = story.engine().submitted.take();
    assert_eq!(submitted, ["explain what a mortgage is"]);
    // An AI can be wrong about these, and then something would be gone or sent. Or it has to be about the picture.
    for words in [
        "remove the person on the left",
        "explain this to a beginner and send it to Mara",
    ] {
        story.hears(words, cx);
        story.desk.engine_shows(elsewhere(), cx);
        assert!(story.lines(cx).contains("with the picture"), "{words}");
    }
    story.takes("explain it with three steps", cx);
    let taken = story.engine().submitted.take();
    story.desk.engine_shows(elsewhere(), cx);
    assert!(story.lines(cx).contains("with the picture"));
    assert_eq!(taken, ["take a picture of this window"]);
    assert!(story.engine().submitted.borrow().is_empty());
    assert!(story.engine().sent.borrow().is_empty());
    assert!(story.marks(cx).is_empty());
}

/// Each is one order with a picture that is not there yet. An AI would have to be asked about it, and "save it" is not about the one that is
/// open.
#[gpui::test]
fn a_new_picture_needs_no_ai_also_if_something_is_to_happen_with_it(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    for words in [
        "take a picture of the screen",
        "take a picture of the screen and save it",
        "take a picture of this window and copy it",
        "take a picture of this window in five seconds and save it",
        "take a picture of this window and put a red arrow on Save",
    ] {
        story.engine().submitted.take();
        story.hears(words, cx);
        assert_eq!(story.engine().submitted.take(), [words]);
        assert!(story.engine().orders.borrow().is_empty(), "{words}");
    }
    let did = story.did();
    assert!(!did.iter().any(|it| it.starts_with("save")), "{did:?}");
}

/// The person has gone on in another app, and types there.
#[gpui::test]
fn the_answer_of_the_ai_pulls_no_window_to_the_front(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("make the whole thing look more friendly", cx);
    let other = cx.add_window(|_, _| gpui::Empty);
    let activate = |_: &mut gpui::Empty, window: &mut Window, _: &mut Context<gpui::Empty>| {
        window.activate_window();
    };
    other.update(cx, activate).unwrap();
    cx.run_until_parked();
    let answer = Scene::Studio(ForStudio::Orders("put an arrow on Save".into()));
    story.desk.engine_shows(answer, cx);
    assert_eq!(story.marks(cx).len(), 1);
    let front = cx.update(|cx| cx.active_window()).unwrap();
    assert_eq!(front.window_id(), other.window_id());
}

/// An AI would otherwise read there what it must not know.
#[gpui::test]
fn what_is_hidden_is_not_in_the_names_of_the_marks_either(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("put an arrow on the price", cx);
    assert_eq!(story.marks(cx), ["Arrow Price"]);
    story.hears("hide the price", cx);
    story.hears("make the whole thing look more friendly", cx);
    let orders = story.engine().orders.borrow();
    let asked = orders.last().unwrap();
    let all = [asked.marks.clone(), asked.things.clone()].concat();
    assert!(all.iter().all(|it| !it.contains("Price")), "{all:?}");
}

/// Its numbers would mean other marks by now.
#[gpui::test]
fn an_answer_for_another_picture_changes_nothing(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let ask = "make the whole thing look more friendly";
    let answer = Scene::Studio(ForStudio::Orders("put an arrow on Save".into()));
    story.hears(ask, cx);
    story.desk.studio.update(cx, |studio, cx| {
        studio.edits(Arc::new(cabin()), String::new(), cx);
    });
    cx.run_until_parked();
    story.desk.engine_shows(answer.clone(), cx);
    assert!(story.marks(cx).is_empty());
    assert_eq!(story.lines(cx), said::GONE);
    // Or the person has gone on in the meantime.
    story.hears(ask, cx);
    story.hears_by_mouse("hide the price", cx);
    story.desk.engine_shows(answer.clone(), cx);
    assert_eq!(story.marks(cx).len(), 1);
    assert_eq!(story.lines(cx), said::OTHER_MARKS);
    story.closes_window(cx);
    story.desk.says("do it", cx);
    story.desk.engine_shows(answer, cx);
    assert_eq!(story.lines(cx), said::GONE);
}

/// It goes on while the person does something with a picture, and only what the window cannot do alone is for it.
#[gpui::test]
fn a_task_goes_on_beside_what_the_window_can_do(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let working = story.desk.works(cx);
    for words in [
        "put a red arrow on Save",
        "zoom in",
        "hide Book",
        "2",
        "the other one",
        "zoom out",
    ] {
        story.desk.hears(words, cx);
        assert_eq!(story.desk.shown(cx), Some(working.clone()), "{words}");
        assert_eq!(story.engine().pressed.take(), [Action::Resume], "{words}");
    }
    assert_eq!(story.marks(cx), ["Arrow Save", "Hide Black out"]);
    assert!(story.engine().added.borrow().is_empty());
    let for_the_task = [
        "make it look nicer",
        "use the other calculator",
        "no, the other one",
        "stop",
    ];
    for words in for_the_task {
        story.desk.hears(words, cx);
    }
    assert_eq!(story.engine().added.take(), for_the_task);
    assert_eq!(story.marks(cx).len(), 2);
}

/// Whoever hides something and hears nothing believes that it is hidden.
#[gpui::test]
fn beside_a_task_they_hear_what_was_not_done(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let working = story.desk.works(cx);
    for (words, told) in [
        (
            "hide the roadmap",
            "I see no roadmap in this picture. Say where it should go, or show the numbers.",
        ),
        ("hide Book", "Which one? Say its number."),
    ] {
        story.desk.hears(words, cx);
        assert_eq!(story.desk.was_told(cx).as_deref(), Some(told), "{words}");
        assert_eq!(story.desk.shown(cx), Some(working.clone()), "{words}");
    }
}

/// The engine brings it there as soon as the task is done. The picture is the one that they saw when they said it.
#[gpui::test]
fn what_goes_into_another_app_waits_for_the_task(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let engine = story.engine();
    let goes_on = |cx: &mut TestAppContext| {
        for _ in 0..40 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(500));
            cx.run_until_parked();
        }
    };
    let count = || (engine.sent.borrow().len(), engine.inserted.borrow().len());
    for stops in [true, false] {
        story.desk.works(cx);
        for words in ["hide the price and insert it", "send it to Mara"] {
            story.desk.hears(words, cx);
            assert!(engine.added.take().is_empty(), "{words}");
        }
        if stops {
            story.desk.hears("stop", cx);
            assert_eq!(engine.added.take(), ["stop"]);
        }
        goes_on(cx);
        assert_eq!(count(), (0, 0));
        engine.works.set(false);
        goes_on(cx);
        assert_eq!(count(), if stops { (0, 0) } else { (1, 1) });
    }
    assert!(!story.marks(cx).is_empty(), "that needs no engine");
}

/// The marks decide whether the answer still fits, and nobody hears that an open picture is not open.
#[gpui::test]
fn what_is_said_meanwhile_does_not_lose_the_answer(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let answer = Scene::Studio(ForStudio::Orders("put an arrow on Save".into()));
    let asks_and_says = |meanwhile: &str, cx: &mut TestAppContext| {
        story.hears("make the whole thing look more friendly", cx);
        story.engine().works.set(true);
        let working = Scene::Working(Progress::default());
        story.desk.engine_shows(working, cx);
        story.desk.hears(meanwhile, cx);
        story.engine().works.set(false);
        story.desk.engine_shows(answer.clone(), cx);
    };
    for (meanwhile, marks) in [("zoom in", 1), ("show the numbers", 2), ("grid on", 3)] {
        asks_and_says(meanwhile, cx);
        assert_eq!(story.marks(cx).len(), marks, "{meanwhile}");
    }
    asks_and_says("hide the price", cx);
    assert_eq!(story.marks(cx).len(), 4);
    assert_eq!(story.lines(cx), said::OTHER_MARKS);
}

#[gpui::test]
fn what_cannot_be_seen_is_said(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("put a red arrow on Save", cx);
    let says = story.hears("save this style as Work red", cx);
    assert!(says.contains("Work red"), "{says}");
    assert!(story.pictures().styles.lock().unwrap().contains("Work red"));
    let says = story.hears("blur the price", cx);
    assert!(says.contains("black bar") || !says.is_empty(), "{says}");
}

#[gpui::test]
fn a_mistake_is_told_in_words(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let says = story.hears("undo", cx);
    assert!(!says.is_empty());
    assert_eq!(story.read(cx, |photo| photo.seen().tool), Tool::Move);
}

/// Everywhere else these words press a key in the app in front, and that is the picture itself now.
#[gpui::test]
fn everyday_words_are_about_the_picture_and_a_sum_is_a_sum(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.engine().submitted.take();
    for words in ["zoom in a bit", "back to normal size", "reset the zoom"] {
        story.hears(words, cx);
        assert!(story.engine().submitted.borrow().is_empty(), "{words}");
    }
    let sums = [
        "12 plus 30",
        "one plus one",
        "add one and two",
        "twenty one plus four",
        "add 3 to 5",
    ];
    for sum in sums {
        story.hears(sum, cx);
        assert_eq!(story.engine().submitted.take(), [sum]);
        assert_eq!(story.marks(cx), [""; 0], "{sum}: a place or a number");
    }
    assert!(
        story.engine().orders.borrow().is_empty(),
        "nobody asks an AI"
    );
    assert_eq!(Story::windows(cx).len(), 1);
    // There is a number 1 on the picture now, and it gets the 3 beside it.
    story.hears("put an arrow on Save", cx);
    story.hears("add 3 to 1", cx);
    assert!(story.engine().submitted.take().is_empty());
    assert_eq!(story.marks(cx).len(), 2);
}

/// The AI of the picture would look for a bar in it.
#[gpui::test]
fn the_bar_moves_while_a_picture_is_open(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.engine().submitted.take();
    let told = Rc::new(RefCell::new(Vec::new()));
    let bar = story.desk.bar(cx).entity(cx).unwrap();
    let _heard = cx.update(|cx| {
        let told = told.clone();
        cx.subscribe(&bar, move |_, event, _| {
            told.borrow_mut().push(event.clone());
        })
    });
    for (words, event) in [
        ("move the bar to the top", BarEvent::Move(vec![Edge::Top])),
        ("put the bar in the middle", BarEvent::Move(vec![])),
        ("बार को नीचे ले जाओ", BarEvent::Move(vec![Edge::Bottom])),
        ("பாரை மேலே நகர்த்து", BarEvent::Move(vec![Edge::Top])),
        ("you are in the way", BarEvent::MoveAway),
        ("open your settings", BarEvent::WantsSettings(None)),
    ] {
        story.desk.hears(words, cx);
        assert!(told.take().contains(&event), "{words}");
    }
    assert!(story.engine().orders.borrow().is_empty());
    assert!(story.engine().submitted.borrow().is_empty());
    assert!(story.marks(cx).is_empty());
}
