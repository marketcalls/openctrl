//! "Undo that" after a presentation, and "do it again" after that.

use super::*;
use crate::slides::Deed;
use crate::slides::fake::Computer;
use openctrl_core::AboutDeciding;
use openctrl_core::ai::AiTrouble;
use openctrl_core::slides::{Change, Changes, Order, Portion, Presentation, Presenter, Slide};

pub(super) fn slide(title: &str) -> Slide {
    Slide {
        title: title.into(),
        ..Slide::default()
    }
}

/// The person has just asked for a presentation with this name, and here it is.
fn makes(desk: &mut Desk, computer: &Computer, name: &str) -> Deed {
    *desk.tools.0.slides.lock().unwrap() = Some(computer.slides());
    makes_more(desk, name)
}

/// Another one, in the same run of openctrl.
fn makes_more(desk: &mut Desk, name: &str) -> Deed {
    let slides = desk.tools.0.slides.lock().unwrap().clone().unwrap();
    let command = slides.begins(None);
    let presentation = Presentation {
        name: name.into(),
        look: Default::default(),
        slides: vec![slide("It runs downhill")],
        ..Presentation::default()
    };
    let written = command.write(&presentation, None, false, &Signal::default());
    assert!(written.is_ok());
    // Any command that has done something.
    desk.says("click new note");
    let deed = command.did().unwrap();
    let mut task = lock(&desk.engine.task);
    let number = task.number;
    task.has_presented(number, Some(deed.clone()), false);
    drop(task);
    deed
}

fn done(scene: Scene) -> (String, bool) {
    match scene {
        Scene::Done { text, undo, .. } => (text, undo.is_some()),
        other => panic!("{other:?}"),
    }
}

fn answer(scene: Scene) -> String {
    match scene {
        Scene::Answer { title, text, .. } => format!("{title}\n{text}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn undo_that_takes_it_back_and_do_it_again_brings_it_back() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    for again in [
        "do it again",
        "Bring it back, please.",
        "redo that",
        "try again",
    ] {
        let (text, can_be_undone) = done(desk.says("undo that"));
        assert!(
            text.starts_with("“Water” is in the") && !can_be_undone,
            "{text}"
        );
        assert!(computer.files("documents").is_empty());
        let back = ("“Water” is back".to_owned(), true);
        assert_eq!(done(desk.says(again)), back, "{again}");
        assert_eq!(computer.files("documents"), ["Water.pptx"]);
    }
    assert_eq!(desk.asked_the_ai(), 0);
}

#[test]
fn whoever_says_it_twice_hears_that_it_is_done() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    desk.says("undo that");
    assert!(answer(desk.says("undo that")).contains("taken back already"));
    // It is still what they mean.
    assert_eq!(done(desk.says("do it again")).0, "“Water” is back");
}

/// The AI has no step for it, so these words must not go there.
#[test]
fn both_work_in_whatever_words() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    for (back, again) in [
        ("take that back", "I want it back"),
        ("undo the presentation", "bring the presentation back"),
        ("undo karo", "redo karo"),
        ("इसे वापस लो", "इसे वापस लाओ"),
        ("அதை திரும்ப எடு", "திரும்ப கொண்டு வா"),
        // Alone, each of them is a key. Right after "undo that" there is nothing else that it can mean.
        ("undo that", "redo"),
    ] {
        let (text, _) = done(desk.says(Wish::spoken(back, None)));
        assert!(text.starts_with("“Water” is in the"), "{back}: {text}");
        let (text, _) = done(desk.says(Wish::spoken(again, None)));
        assert_eq!(text, "“Water” is back", "{again}");
    }
    let (text, _) = done(desk.says(Wish::spoken("undo karo", Some("Undo."))));
    assert!(text.starts_with("“Water” is in the"), "{text}");
    assert_eq!(desk.asked_the_ai(), 0);
}

/// Each time it is about the one before, and what was taken back comes again in the same order.
#[test]
fn undo_that_goes_back_one_command_each_time() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    makes_more(&mut desk, "Tea");
    for (words, text, files) in [
        ("undo that", "“Tea” is in the", vec!["Water.pptx"]),
        ("undo that", "“Water” is in the", vec![]),
        ("do it again", "“Water” is back", vec!["Water.pptx"]),
        (
            "do it again",
            "“Tea” is back",
            vec!["Tea.pptx", "Water.pptx"],
        ),
        ("undo that", "“Tea” is in the", vec!["Water.pptx"]),
    ] {
        let (told, _) = done(desk.says(words));
        assert!(told.starts_with(text), "{told}");
        assert_eq!(computer.files("documents"), files, "{told}");
    }
    desk.says("undo that");
    assert!(answer(desk.says("undo that")).contains("taken back already"));
}

/// What stands before a presentation that was taken back is something that the person did with their words, and it stays.
#[test]
fn a_second_undo_that_leaves_everything_else_alone() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    desk.says("click new note");
    makes_more(&mut desk, "Tea");
    desk.says("undo that");
    assert!(answer(desk.says("undo that")).contains("taken back already"));
    assert_eq!(computer.files("documents"), ["Water.pptx"]);
}

#[test]
fn after_a_question_it_still_comes_again() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    desk.says("undo that");
    let says = Ok(vec![Step::Say("Far.".into())]);
    desk.tools.0.replies.lock().unwrap().push_back(says);
    desk.says("how far is the moon");
    assert_eq!(done(desk.says("bring it back")).0, "“Water” is back");
}

/// The task had written the first ten of twenty slides when the person took them back. It goes on, and nothing may be missing then.
#[test]
fn whoever_takes_it_back_and_goes_on_gets_all_of_it() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    *desk.tools.0.slides.lock().unwrap() = Some(computer.slides());
    let portion = |slides: std::ops::RangeInclusive<usize>, more| {
        Step::Slides(Order::Make(Portion {
            name: "Maps".into(),
            slides: slides.map(|it| slide(&format!("Fact {it}"))).collect(),
            more,
            ..Portion::default()
        }))
    };
    let replies = |desk: &Desk, all: Vec<Result<Vec<Step>, AiTrouble>>| {
        desk.tools.0.replies.lock().unwrap().extend(all);
    };
    replies(
        &desk,
        vec![
            Ok(vec![portion(1..=10, true)]),
            Err(AiTrouble::Limit("No credit left.".into())),
        ],
    );
    computer.shows_what_opens(&desk.tools);
    desk.says("make a presentation with twenty slides about maps");
    *desk.tools.0.front_id.lock().unwrap() = None;
    let (text, _) = done(desk.says("undo that"));
    assert!(text.starts_with("“Maps” is in the"), "{text}");
    // The AI has not noticed, and sends the rest. Then it hears that the beginning is gone.
    replies(
        &desk,
        vec![
            Ok(vec![portion(11..=20, false)]),
            Ok(vec![
                portion(1..=10, true),
                portion(11..=20, false),
                Step::Done("It is open.".into()),
            ]),
        ],
    );
    computer.shows_what_opens(&desk.tools);
    assert_eq!(done(desk.says("go on")).0, "It is open");
    assert_eq!(computer.files("documents"), ["Maps.pptx"]);
    let kept = computer.slides().begins(None).kept();
    assert_eq!(kept[0].presentation.slides.len(), 20);
    *desk.tools.0.front_id.lock().unwrap() = None;
    let (text, _) = done(desk.says("undo that"));
    assert!(text.starts_with("“Maps” is in the"), "{text}");
    assert!(computer.files("documents").is_empty());
}

/// "Undo that" right after "decisions first" is about the way to decide, in whatever words. What was made before is what the next one is
/// about.
#[test]
fn a_way_that_was_chosen_after_the_slides_goes_back_first() {
    for words in [
        "undo that",
        "take that back",
        "change it back",
        "undo karo",
        "इसे वापस लो",
        "அதை திரும்ப எடு",
    ] {
        let (mut desk, computer) = (Desk::new(), Computer::default());
        makes(&mut desk, &computer, "Water");
        answer(desk.says("decisions first"));
        // Nobody has to think about it, also not while they still speak.
        desk.engine.hears(words, true);
        answer(desk.says(words));
        let about = desk.tools.0.about_deciding.lock().unwrap().clone();
        assert_eq!(about.last(), Some(&AboutDeciding::AsBefore), "{words}");
        assert_eq!(computer.files("documents"), ["Water.pptx"], "{words}");
        let (text, _) = done(desk.says(words));
        assert!(text.starts_with("“Water” is in the"), "{words}: {text}");
        assert_eq!(desk.asked_the_ai(), 0, "{words}");
    }
}

/// The same right after they have chosen a mode. That is never changed by such a word alone, so they hear how to have the other one.
#[test]
fn a_mode_that_was_chosen_after_the_slides_is_meant_first() {
    for words in [
        "undo that",
        "take that back",
        "change it back",
        "undo karo",
        "इसे वापस लो",
        "அதை திரும்ப எடு",
    ] {
        let (mut desk, computer) = (Desk::new(), Computer::default());
        makes(&mut desk, &computer, "Water");
        answer(desk.says("safe mode"));
        desk.engine.hears(words, true);
        let told = answer(desk.says(words));
        assert!(told.contains("Say “YOLO mode”"), "{words}: {told}");
        assert!(!*desk.tools.0.no_questions.lock().unwrap(), "{words}");
        assert_eq!(computer.files("documents"), ["Water.pptx"], "{words}");
        let (text, _) = done(desk.says(words));
        assert!(text.starts_with("“Water” is in the"), "{words}: {text}");
        assert_eq!(desk.asked_the_ai(), 0, "{words}");
    }
}

/// A coding agent works on while the person chooses, and then its slides are the last thing that was done.
#[test]
fn slides_that_an_agent_makes_after_the_choice_go_back_first() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    let deed = makes(&mut desk, &computer, "Water");
    answer(desk.says("decisions first"));
    lock(&desk.engine.task).agent_has_presented("A coding agent", deed);
    let (text, _) = done(desk.says("undo that"));
    assert!(text.starts_with("“Water” is in the"), "{text}");
    let about = desk.tools.0.about_deciding.lock().unwrap().clone();
    assert!(!about.contains(&AboutDeciding::AsBefore), "{about:?}");
}

/// By then, "it" is something else.
#[test]
fn do_it_again_is_only_about_what_was_taken_back_right_before() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    desk.says("undo that");
    desk.says("click new note");
    desk.says("do it again");
    assert!(computer.files("documents").is_empty());
}

#[test]
fn the_button_does_the_same() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    desk.asks(|engine, show| {
        lock(&engine.task).show = Some(show);
        engine.press(openctrl_core::Action::Undo);
    });
    let (text, _) = done(desk.next());
    assert!(text.starts_with("“Water” is in the"), "{text}");
    assert!(computer.files("documents").is_empty());
}

/// Nobody asks for it, because it is theirs now.
#[test]
fn what_somebody_has_changed_since_stays_and_the_person_hears_why() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    makes(&mut desk, &computer, "Water");
    std::fs::write(computer.documents().join("Water.pptx"), "an hour of work").unwrap();
    let why = answer(desk.says("undo that"));
    assert!(why.contains("Somebody has worked on “Water”"), "{why}");
    assert_eq!(computer.files("documents"), ["Water.pptx"]);
}

#[test]
fn undo_that_also_takes_back_what_a_coding_agent_made() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    let deed = makes(&mut desk, &computer, "Water");
    let agent = "A coding agent";
    lock(&desk.engine.task).agent_has_presented(agent, deed);
    let (text, _) = done(desk.says("undo that"));
    assert!(text.starts_with("“Water” is in the"), "{text}");
    assert_eq!(done(desk.says("do it again")).0, "“Water” is back");
    assert!(
        done(desk.says("undo that"))
            .0
            .starts_with("“Water” is in the")
    );
}

/// Also while the person still speaks, or it would be asked something else later, and its first answer would be for nothing.
#[test]
fn the_ai_hears_of_presentations_only_if_openctrl_can_make_them() {
    for can in [false, true] {
        let computer = Computer::default();
        let mut desk = Desk::new();
        *desk.tools.0.slides.lock().unwrap() = can.then(|| computer.slides());
        // A question, because an order would be sent back until there is a presentation.
        let asks = "what is water made of";
        let says = || Ok(vec![Step::Say("Of two gases.".into())]);
        desk.tools
            .0
            .replies
            .lock()
            .unwrap()
            .extend([says(), says()]);
        let job = Job::new(asks);
        job.think_ahead(
            &desk.tools,
            &desk.tools,
            None,
            &Signal::default(),
            Default::default(),
        );
        desk.says(asks);
        assert_eq!(*desk.tools.0.presents.lock().unwrap(), [can, can]);
    }
}

/// From the words to the file, with everything between them that is not the screen or the AI.
#[test]
fn what_the_ai_makes_and_changes_can_be_taken_back_step_by_step() {
    let (mut desk, computer) = (Desk::new(), Computer::default());
    *desk.tools.0.slides.lock().unwrap() = Some(computer.slides());
    let file = || std::fs::read(computer.documents().join("Notes.pptx")).unwrap();
    let asks = |desk: &mut Desk, words: &str, order: Order, done: &str| {
        let steps = vec![Step::Slides(order), Step::Done(done.into())];
        desk.tools.0.replies.lock().unwrap().push_back(Ok(steps));
        computer.shows_what_opens(&desk.tools);
        self::done(desk.says(words))
    };
    let makes = Order::Make(Portion {
        name: "Notes".into(),
        slides: vec![slide("Rivers"), slide("Lakes")],
        ..Portion::default()
    });
    let made = asks(
        &mut desk,
        "make a presentation about water",
        makes,
        "It is open.",
    );
    assert_eq!(made, ("It is open".into(), true));
    assert_eq!(computer.opened(), ["Notes in Slide Studio"]);
    let first = file();

    let adds = Order::Change(Changes {
        all: vec![Change::AddAfter {
            slide: 2,
            new: Box::new(slide("Seas")),
        }],
        ..Changes::default()
    });
    let added = asks(
        &mut desk,
        "add a slide about the sea",
        adds,
        "It has three now.",
    );
    assert_eq!(added, ("It has three now".into(), true));
    assert!(file() != first);

    *desk.tools.0.front_id.lock().unwrap() = None;
    assert_eq!(
        done(desk.says("undo that")).0,
        "“Notes” is as it was before"
    );
    assert!(file() == first);
    assert_eq!(done(desk.says("do it again")).0, "“Notes” is back");
    assert!(file() != first);
}
