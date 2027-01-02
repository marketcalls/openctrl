//! The button "Insert" and "insert it": the finished picture goes into the app that was used before.

use super::without_editor::{done, says};
use super::*;
use std::sync::atomic::Ordering;

impl Desk {
    /// In front is an app with a message that one can write in.
    fn with_a_message() -> Desk {
        let desk = Desk::new();
        *desk.tools.0.text.lock().unwrap() = Some("Look at this: ".into());
        desk
    }

    /// No picture can go into that.
    fn with_files_in_front() -> Desk {
        let desk = Desk::with_a_message();
        *desk.tools.0.front_id.lock().unwrap() = Some("com.apple.finder".into());
        desk
    }

    fn inserts(&mut self) -> Scene {
        self.asks(|engine, show| engine.insert(&finished(), show));
        self.next()
    }
}

#[test]
fn it_is_pasted_and_nothing_else_happens() {
    let mut desk = Desk::with_a_message();
    let (text, _) = done(desk.inserts());
    assert!(text.contains("Notes"), "{text}");
    assert_eq!(desk.tools.0.board.counts(), [1, 1, 1]);
    let text = desk.tools.0.text.lock().unwrap().clone().unwrap();
    assert!(text.starts_with("Look at this: ") && text.ends_with('\u{fffc}'));
    // Nothing that would send it.
    assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 0);
    assert_eq!(desk.asked_the_ai(), 0);
    assert!(desk.took().is_empty());
}

#[test]
fn it_is_not_pasted_a_second_time_by_itself() {
    let mut desk = Desk::with_a_message();
    desk.inserts();
    desk.says("try again");
    assert_eq!(desk.tools.0.board.pasted.load(Ordering::SeqCst), 1);
}

/// The person hears that they should open the right text and say it again. The windows for pictures know which one it is, and how it
/// looks by then: something may have been hidden in it meanwhile.
#[test]
fn what_found_no_place_can_be_inserted_after_all() {
    let again = || Scene::Studio(ForStudio::InsertAgain);
    for words in ["insert it", "Insert the picture.", "try again"] {
        for goes_elsewhere in [false, true] {
            let mut desk = Desk::with_files_in_front();
            let text = says(desk.inserts());
            assert!(text.contains("only as a file"), "{text}");
            if goes_elsewhere {
                desk.says("show my videos");
            }
            *desk.tools.0.front_id.lock().unwrap() = None;
            assert_eq!(desk.says(words), again(), "{words}, {goes_elsewhere}");
            done(desk.inserts());
            assert_ne!(desk.says(words), again(), "{words}: it is there now");
            assert_eq!(desk.tools.0.board.pasted.load(Ordering::SeqCst), 1);
        }
    }
}

/// An hour later "insert it" is about something else, and so it is if nobody wanted to insert a picture.
#[test]
fn only_a_picture_that_waits_for_a_place_is_meant() {
    let mut desk = Desk::with_files_in_front();
    let again = Scene::Studio(ForStudio::InsertAgain);
    assert_ne!(desk.says("insert it"), again);
    desk.inserts();
    desk.engine.worker.last.was_long_ago();
    assert_ne!(desk.says("insert it"), again);
}

#[test]
fn what_cannot_be_lent_is_told() {
    let mut desk = Desk::with_a_message();
    *desk.tools.0.board.stays.lock().unwrap() = Some("A password lies there.\nSay “save it”.");
    let text = says(desk.inserts());
    assert!(text.contains("A password lies there"), "{text}");
    assert_eq!(desk.tools.0.board.counts(), [0, 0, 0]);
}

#[test]
fn without_the_stop_keys_nothing_is_pasted() {
    let mut desk = Desk::with_a_message();
    *desk.tools.0.cannot_stop.lock().unwrap() = true;
    assert!(matches!(desk.inserts(), Scene::Problem { .. }));
    assert_eq!(desk.tools.0.board.counts(), [0, 0, 0]);
}

/// The app itself knows best how to take it out again.
#[test]
fn undo_is_for_the_app_then() {
    let mut desk = Desk::with_a_message();
    desk.inserts();
    let (text, _) = done(desk.says("undo that"));
    assert_eq!(text, "Pressed undo");
    assert!(desk.did().is_empty());
    assert_eq!(desk.asked_the_ai(), 0);
}
