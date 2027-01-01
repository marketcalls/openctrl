//! "Undo that" after a presentation, and "do it again" after that.

use super::*;
use crate::slides::fake::Computer;
use openctrl_core::slides::{Presentation, Presenter, Slide};

/// The person has just asked for a presentation with this name, and here it is.
fn makes(desk: &mut Desk, computer: &Computer, name: &str) -> slides::Deed {
    let slides = computer.slides();
    let command = slides.begins(None);
    let presentation = Presentation {
        name: name.into(),
        look: Default::default(),
        slides: vec![Slide {
            title: "It runs downhill".into(),
            ..Slide::default()
        }],
    };
    let written = command.write(&presentation, None, false, &Signal::default());
    assert!(written.is_ok());
    *desk.tools.0.slides.lock().unwrap() = Some(slides);
    // Any command that has done something.
    desk.says("click new note");
    let deed = command.did().unwrap();
    let task = lock(&desk.engine.task);
    task.has_presented(task.number, Some(deed.clone()), &desk.engine.worker.last);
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
    lock(&desk.engine.task).agent_did = Some(crate::engine::LastCall {
        name: "A coding agent".into(),
        slides: Some(deed),
        since: std::time::SystemTime::now(),
    });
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
        let says = || Ok(vec![Step::Say("Which one?".into())]);
        desk.tools
            .0
            .replies
            .lock()
            .unwrap()
            .extend([says(), says()]);
        let job = Job::new("make a presentation about water");
        job.think_ahead(
            &desk.tools,
            &desk.tools,
            &Signal::default(),
            Default::default(),
        );
        desk.says("make a presentation about water");
        assert_eq!(*desk.tools.0.presents.lock().unwrap(), [can, can]);
    }
}
