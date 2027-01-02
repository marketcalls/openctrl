//! Save, copy and read a picture without any window.

use super::fake::id;
use super::*;
use openctrl_core::album::Id;
use openctrl_core::editor::Format;
use openctrl_core::screen::Word;

pub fn done(scene: Scene) -> (String, Option<String>) {
    match scene {
        Scene::Done { text, undo, .. } => (text, undo),
        other => panic!("{other:?}"),
    }
}

/// The title and what stands below it.
pub fn says(scene: Scene) -> String {
    match scene {
        Scene::Answer { title, text, .. } | Scene::Problem { title, text, .. } => {
            format!("{title}\n{text}")
        }
        other => panic!("{other:?}"),
    }
}

const SAVED: &str = "Saved as “Our cabin” in Screenshots";

fn saves(format: Option<Format>) -> String {
    format!("save {}, 2 x 1, {format:?}", id())
}

fn deletes(id: &Id) -> String {
    format!("delete {id}")
}

#[test]
fn a_picture_is_saved_and_in_the_library_without_any_window() {
    let mut desk = Desk::new();
    let scene = desk.says("take a picture of this window and save it");
    assert_eq!(done(scene), (SAVED.into(), Some("Undo".into())));
    assert_eq!(desk.took()[0].then, Then::Save);
    assert_eq!(desk.did(), ["keep Our cabin".into(), saves(None)]);
    assert_eq!(desk.asked_the_ai(), 0);
}

#[test]
fn a_copied_picture_is_in_the_library_too() {
    let mut desk = Desk::new();
    let scene = desk.says("copy a picture of this window");
    // What was on the clipboard before is gone, so there is nothing that could be undone.
    assert_eq!(done(scene), ("Copied".into(), None));
    assert_eq!(desk.did(), ["keep Our cabin", "copy 2 x 1"]);
}

/// Whoever wants words did not ask for a picture.
#[test]
fn words_are_copied_and_no_picture_is_kept() {
    let mut desk = Desk::new();
    let words = [["Our", "cabin"], ["sleeps", "four"]];
    *desk.tools.0.words.lock().unwrap() = words.map(|line| line.map(word).into()).into();
    let scene = desk.says("copy the text in this window");
    assert_eq!(done(scene), ("The words are copied".into(), None));
    assert_eq!(desk.did(), ["copy the words Our cabin\nsleeps four"]);
    *desk.tools.0.words.lock().unwrap() = Vec::new();
    let scene = desk.says("copy the text in this window");
    assert!(says(scene).contains("no text"));
    assert!(desk.did().is_empty());
}

fn word(text: &str) -> Word {
    Word {
        text: text.into(),
        place: taken().place,
    }
}

#[test]
fn undo_takes_a_saved_picture_back_once() {
    // Nothing stands for the button.
    for words in [
        None,
        Some("undo that"),
        Some("take that back"),
        Some("इसे वापस लो"),
        Some("அதை திரும்ப எடு"),
    ] {
        let mut desk = Desk::new();
        desk.says("take a picture of this window and save it");
        desk.did();
        let scene = match words {
            None => desk.presses(Action::Undo),
            Some(words) => desk.says(words),
        };
        assert_eq!(done(scene).0, "Deleted", "{words:?}");
        assert_eq!(desk.did(), [deletes(&id())]);
        // It is gone, and nobody means the picture before that.
        let scene = desk.says("undo that");
        assert!(says(scene).contains("taken back already"));
        assert!(desk.did().is_empty());
        assert_eq!(desk.asked_the_ai(), 0);
    }
}

/// "Do it again" right after "undo that" is about what went, and not about the command before. A second picture is not what they want.
#[test]
fn what_was_taken_back_comes_again() {
    for words in ["do it again", "bring it back", "इसे वापस लाओ"] {
        let mut desk = Desk::new();
        desk.says("take a picture of this window and save it");
        desk.took();
        for _ in 0..2 {
            desk.did();
            desk.says("undo that");
            assert_eq!(desk.did(), [deletes(&id())], "{words}");
            let (text, undo) = done(desk.says(words));
            assert_eq!((&*text, undo.as_deref()), ("It is back", Some("Undo")));
            assert_eq!(desk.did(), ["bring back 1"]);
        }
        assert!(desk.took().is_empty());
        assert_eq!(desk.asked_the_ai(), 0);
    }
}

/// It stays gone, and "undo that" says so.
#[test]
fn what_cannot_come_again_says_why() {
    let mut desk = Desk::new();
    desk.says("take a picture of this window and save it");
    desk.says("undo that");
    desk.fails("bring", "It was deleted too long ago.");
    let text = says(desk.says("do it again"));
    assert!(text.contains("too long ago"), "{text}");
    assert!(says(desk.says("undo that")).contains("taken back already"));
    assert_eq!(desk.asked_the_ai(), 0);
}

/// What was done since then is meant.
#[test]
fn undo_is_about_the_last_thing_that_was_done() {
    let mut desk = Desk::with(FakeTools::saying([
        vec![press(), Step::Done("There is a new note.".into())],
        vec![Step::Done("It is gone.".into())],
    ]));
    desk.says("take a picture of this window and save it");
    desk.says("make a new note");
    desk.did();
    let asked = desk.asked_the_ai();
    desk.says("undo that");
    assert!(desk.did().is_empty(), "the picture stays");
    assert!(desk.asked_the_ai() > asked);
}

/// An answer changes nothing.
#[test]
fn a_question_in_between_changes_nothing_about_undo() {
    let mut desk = Desk::with(FakeTools::saying([vec![Step::Say("It is ten.".into())]]));
    desk.says("take a picture of this window and save it");
    desk.says("how late is it in the note");
    desk.did();
    desk.says("undo that");
    assert_eq!(desk.did(), [deletes(&id())]);
}

#[test]
fn a_picture_that_cannot_be_saved_is_still_in_the_library() {
    let mut desk = Desk::new();
    desk.fails(
        "save",
        "The disk is full. Delete something, and say it again.",
    );
    let text = says(desk.says("take a picture of this window and save it"));
    assert!(text.contains("The disk is full"), "{text}");
    assert!(text.contains("in your pictures"), "{text}");
    desk.did();
    // "Undo that" would delete the only one that there is.
    desk.says("undo that");
    assert!(desk.did().is_empty());
}

#[test]
fn a_picture_that_the_library_cannot_keep_is_saved_all_the_same() {
    let mut desk = Desk::new();
    desk.fails("keep", "The library cannot be written.");
    let text = says(desk.says("take a picture of this window and save it"));
    assert!(text.contains(SAVED) && text.contains("The library cannot be written"));
    assert_eq!(desk.did().len(), 2);
    let text = says(desk.says("copy a picture of this window"));
    assert!(text.contains("Copied") && text.contains("The library cannot be written"));
}

#[test]
fn whoever_gets_only_a_part_of_a_long_page_hears_it() {
    let mut desk = Desk::new();
    *desk.tools.0.incomplete.lock().unwrap() = Some("The page moved by itself.".into());
    let text = says(desk.says("save a picture of this page from top to bottom"));
    assert!(
        text.contains(SAVED) && text.contains("The page moved by itself"),
        "{text}"
    );
}

/// Somebody else could not tell which of the two pictures is the right one.
#[test]
fn again_takes_no_second_picture_by_itself() {
    for words in [
        "take a picture of this window",
        "take a picture of this window and save it",
        "copy a picture of this window",
    ] {
        let mut desk = Desk::new();
        desk.says(words);
        assert_eq!(desk.took().len(), 1, "{words}");
        desk.says("try again");
        assert!(desk.took().is_empty(), "{words}");
    }
    // Nothing came of this one, so it is what they mean.
    let mut desk = Desk::new();
    desk.cannot(NotTaken::Trouble(Trouble::Failed(
        "There is no window.".into(),
    )));
    desk.says("take a picture of this window");
    desk.took();
    desk.says("try again");
    assert_eq!(desk.took().len(), 1);
}

#[test]
fn a_picture_is_never_learned() {
    let mut desk = Desk::new();
    for words in [
        "take a picture of this window",
        "take a picture of this window and save it",
        "copy a picture of this window",
    ] {
        desk.says(words);
        assert!(desk.tools.0.memory.lock().unwrap().find(words).is_none());
    }
}
