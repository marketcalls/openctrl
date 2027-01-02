//! "Send it to Mara": an ordinary task of the AI, while the finished picture lies on the clipboard.

use super::presented::slide;
use super::without_editor::{done, says};
use super::*;
use crate::slides::fake::Computer;
use openctrl_core::action::{self, Keys};
use openctrl_core::ai::AiTrouble;
use openctrl_core::screen::ControlId;
use openctrl_core::slides::{Picture, Presentation, Presenter};
use serde_json::json;
use std::sync::atomic::Ordering;

const WISH: &str = "send it to Mara";

pub fn pastes() -> Step {
    let keys = Keys {
        key: "v".into(),
        main: true,
        ..Keys::default()
    };
    Step::Do(action::Action::Key(ControlId(5), keys))
}

fn is_sent() -> Step {
    Step::Done("Mara has the picture.".into())
}

/// A chat with a message in front, and an AI that says this.
pub(in crate::engine) fn desk(replies: impl IntoIterator<Item = Vec<Step>>) -> Desk {
    let desk = Desk::with(FakeTools::saying(replies));
    *desk.tools.0.text.lock().unwrap() = Some(String::new());
    desk
}

impl Desk {
    fn sends(&mut self) -> Scene {
        self.asks(|engine, show| engine.send(&WISH.into(), &finished(), show));
        self.next()
    }

    fn pastes(&self) -> [usize; 3] {
        self.tools.0.board.counts()
    }
}

#[test]
fn the_ai_hears_that_the_picture_lies_there_and_who_says_so() {
    let mut desk = desk([vec![pastes()], vec![is_sent()]]);
    assert_eq!(done(desk.sends()).0, "Mara has the picture");
    assert_eq!(desk.pastes(), [1, 1, 1]);
    let (told, said) = (&desk.tools.0.told, &desk.tools.0.said);
    assert!(told.lock().unwrap()[0].contains("clipboard"));
    let said = said.lock().unwrap();
    assert!(said.contains(WISH));
    assert!(!said.contains("clipboard"), "the person did not say that");
}

/// Whatever was copied in between is not for Mara.
#[test]
fn what_the_person_copies_meanwhile_is_not_pasted() {
    let mut desk = desk([
        vec![pastes()],
        vec![Step::Say("The picture is not there any more.".into())],
    ]);
    let board = desk.tools.0.board.clone();
    let thinks = desk.tools.0.thinking.lock().unwrap();
    let (show, scenes) = Show::new();
    desk.engine.send(&WISH.into(), &finished(), show);
    desk.scenes = scenes;
    while *desk.tools.0.asked.lock().unwrap() == 0 {
        sleep(Duration::from_millis(2));
    }
    board.has_picture.store(false, Ordering::SeqCst);
    drop(thinks);
    desk.next();
    assert_eq!(board.pasted.load(Ordering::SeqCst), 0);
    assert_eq!(board.pasted_else.load(Ordering::SeqCst), 0);
    assert_eq!(board.given_back.load(Ordering::SeqCst), 1);
}

#[test]
fn it_goes_on_with_the_picture() {
    let mut desk = desk([]);
    let lost = Err(AiTrouble::Limit("No credit left.".into()));
    *desk.tools.0.replies.lock().unwrap() = [lost, Ok(vec![pastes()]), Ok(vec![is_sent()])].into();
    assert!(matches!(desk.sends(), Scene::Problem { .. }));
    // Nobody waits with a clipboard that is not theirs.
    assert_eq!(desk.pastes(), [1, 0, 1]);
    assert_eq!(done(desk.says("go on")).0, "Mara has the picture");
    assert_eq!(desk.pastes(), [2, 1, 2]);
}

/// The next picture is another one, and it may be for somebody else.
#[test]
fn it_is_never_learned_and_never_sent_once_more_by_itself() {
    let mut desk = desk([vec![pastes()], vec![is_sent()]]);
    desk.sends();
    let memory = desk.tools.0.memory.lock().unwrap();
    assert!(memory.find(WISH).is_none());
    drop(memory);
    desk.says("try again");
    assert_eq!(desk.pastes(), [1, 1, 1]);
}

/// The newest one in the library can be another one. Then that would stand on the slide, and nobody notices it before the talk.
#[test]
fn the_picture_that_goes_along_is_the_one_on_the_slide() {
    let computer = Computer::default();
    let other = Pixmap::new(30, 30).unwrap();
    *computer.0.newest.lock().unwrap() = Some(Finished {
        picture: Arc::new(other),
        ..finished()
    });
    let change = json!({"do": "change_slides", "changes": [{"slide": 1, "what": "change", "with": {"picture": "newest"}}]});
    let change = openctrl_core::steps::read_step(&change).unwrap();
    let mut desk = desk([vec![change, Step::Done("It is on slide 1.".into())]]);
    let slides = computer.slides();
    let command = slides.begins(None);
    let water = Presentation {
        name: "Water".into(),
        look: Default::default(),
        slides: vec![slide("It runs downhill")],
        ..Presentation::default()
    };
    command
        .write(&water, None, false, &Signal::default())
        .unwrap();
    *desk.tools.0.slides.lock().unwrap() = Some(slides);
    computer.shows_what_opens(&desk.tools);
    desk.asks(|engine, show| engine.send(&"put it on slide 1".into(), &finished(), show));
    assert_eq!(done(desk.next()).0, "It is on slide 1");
    assert!(desk.tools.0.told.lock().unwrap()[0].contains("\u{201c}newest\u{201d} is this one"));
    let expected = command.with_picture(Some(finished()));
    let expected = expected.newest_picture().unwrap().map(Picture::Kept);
    let kept = computer.slides().begins(None).kept();
    assert_eq!(kept[0].presentation.slides[0].picture, expected);
    assert!(expected.is_some());
}

/// A task with the same words was learned before. It would send without the picture.
#[test]
fn what_was_learned_before_is_not_done_instead() {
    let mut desk = desk([vec![press(), is_sent()], vec![pastes()], vec![is_sent()]]);
    desk.says(WISH);
    desk.sends();
    assert_eq!(desk.pastes(), [1, 1, 1]);
}

#[test]
fn whoever_has_no_ai_hears_it_and_the_clipboard_stays() {
    let mut desk = desk([]);
    *desk.tools.0.no_ai.lock().unwrap() = true;
    let Scene::Problem { title, .. } = desk.sends() else {
        panic!("nobody can send it");
    };
    assert_eq!(title, "This needs an AI");
    assert_eq!(desk.pastes(), [0, 0, 0]);
}

#[test]
fn what_lies_there_and_cannot_come_back_stays() {
    let mut desk = desk([vec![pastes()], vec![is_sent()]]);
    *desk.tools.0.board.stays.lock().unwrap() = Some("A password lies there.\nSay “copy it”.");
    let text = says(desk.sends());
    assert!(text.contains("A password lies there"), "{text}");
    assert_eq!(desk.asked_the_ai(), 0);
}
