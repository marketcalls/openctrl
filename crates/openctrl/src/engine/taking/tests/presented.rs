//! "Undo that" after a presentation, and "do it again" after that.

use super::*;
use crate::slides::fake::{Computer, studio};
use openctrl_core::slides::{Change, Order, Portion, Presentation, Presenter, Slide};

pub(super) fn slide(title: &str) -> Slide {
    Slide {
        title: title.into(),
        ..Slide::default()
    }
}

/// The person has just asked for a presentation with this name, and here it is.
fn makes(desk: &mut Desk, computer: &Computer, name: &str) -> slides::Deed {
    let slides = computer.slides();
    let command = slides.begins(None);
    let presentation = Presentation {
        name: name.into(),
        look: Default::default(),
        slides: vec![slide("It runs downhill")],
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

impl Desk {
    /// The app is in front as soon as it has the next file. Before that, something else is.
    pub(in crate::engine) fn shows_what_opens(&self, computer: &Computer) {
        *self.tools.0.front_id.lock().unwrap() = None;
        let shows = self.tools.0.clone();
        let opened = computer.opened().len();
        let computer = computer.clone();
        std::thread::spawn(move || {
            while computer.opened().len() == opened {
                sleep(Duration::from_millis(2));
            }
            *shows.front_id.lock().unwrap() = Some(studio().id);
        });
    }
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
        desk.shows_what_opens(&computer);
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

    let adds = Order::Change {
        name: None,
        changes: vec![Change::AddAfter {
            slide: 2,
            new: Box::new(slide("Seas")),
        }],
    };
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
