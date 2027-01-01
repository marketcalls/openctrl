//! The same picture in the editor and in the library. What somebody does with it in one of them counts in the other.

use super::*;
use crate::studio::Pictures;
use crate::studio::library::LibraryWindow;
use openctrl_core::album::{Does, Find, Search, Which};
use openctrl_core::editor::Use;
use std::sync::atomic::Ordering;

impl Story {
    /// In the library, and wherever the person is. Returns what they read of it.
    fn finds(&self, does: Does, cx: &mut TestAppContext) -> String {
        let find = Find {
            does,
            only_here: false,
        };
        self.desk
            .studio
            .update(cx, |studio, cx| studio.finds(find, cx));
        cx.run_until_parked();
        self.lines(cx)
    }

    fn uses(&self, used: Use, cx: &mut TestAppContext) -> String {
        self.finds(Does::Use(used, newest()), cx)
    }

    fn first(&self) -> Id {
        let cards = self.pictures().cards.lock().unwrap();
        cards.last().expect("something was taken").id.clone()
    }

    /// How many pictures stand below the one in the editor.
    fn row(&self, cx: &mut TestAppContext) -> usize {
        let now = self.pictures().now();
        self.desk.studio.read_with(cx, |studio, _| {
            studio.editor.known.borrow().last_pictures(None, &now).len()
        })
    }

    fn library(cx: &TestAppContext) -> Option<WindowHandle<LibraryWindow>> {
        cx.windows().into_iter().find_map(|it| it.downcast())
    }
}

fn newest() -> Which {
    Which::Found(Search {
        most: Some(1),
        ..Search::default()
    })
}

/// Something was hidden only this moment, and the library has nothing of that yet. Its older state never leaves openctrl.
#[gpui::test]
fn what_is_hidden_in_the_editor_is_hidden_in_the_library(cx: &mut TestAppContext) {
    let uses = [
        Use::Copy,
        Use::CopyWords,
        Use::Print,
        Use::Insert,
        Use::Save(None),
    ];
    let story = Story::begins(cx);
    for used in uses {
        story.hears_by_mouse("hide the price", cx);
        story.did();
        story.uses(used.clone(), cx);
        let did = story.did();
        let at = |begins: &str| did.iter().position(|it| it.starts_with(begins));
        let taken = at("finished").or(at("words"));
        assert!(
            at("leave").is_some() && at("leave") < taken,
            "{used:?}: {did:?}"
        );
    }
}

/// The disk is full, for example. Then it is better to have no picture than the older one.
#[gpui::test]
fn what_could_not_be_kept_does_not_leave_by_the_library(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story.pictures().is_full.store(true, Ordering::Relaxed);
    for is_closed in [false, true] {
        if is_closed {
            story.closes_window(cx);
        }
        story.did();
        for used in [Use::Copy, Use::CopyWords, Use::Insert] {
            let says = story.uses(used.clone(), cx);
            assert!(says.contains("open it"), "{used:?}: {says}");
        }
        let did = story.did();
        let has_left = |it: &String| it.starts_with("copy") || it.starts_with("finished");
        assert!(!did.iter().any(has_left), "{did:?}");
        assert!(story.engine().inserted.borrow().is_empty());
    }
    // Others are not held up by that.
    story.pictures().is_full.store(false, Ordering::Relaxed);
    assert_eq!(story.uses(Use::Copy, cx), "Copied");
}

/// "Add picture 2" puts one of them beside the one in the window, and that one may be just closed.
#[gpui::test]
fn a_picture_comes_into_another_one_as_it_was_left(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story.pictures().is_full.store(true, Ordering::Relaxed);
    story.takes("", cx);
    story.did();
    story.hears("add the last picture", cx);
    let did = story.did();
    assert!(!did.iter().any(|it| it.starts_with("finished")), "{did:?}");
    story.pictures().is_full.store(false, Ordering::Relaxed);
    story.hears("add the last picture", cx);
    let did = story.did();
    let at = |begins: &str| did.iter().position(|it| it.starts_with(begins));
    assert!(
        at("leave").is_some() && at("leave") < at("finished"),
        "{did:?}"
    );
}

/// "Try again" is about the one that went out last, and not about the one in the window.
#[gpui::test]
fn what_found_no_place_may_come_from_the_library(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let first = story.first();
    story.takes("", cx);
    let newest = story.pictures().cards.lock().unwrap()[0].id.clone();
    story.opens(&first, cx);
    story.hears("insert it", cx);
    story.uses(Use::Insert, cx);
    assert_eq!(story.engine().inserted.take().len(), 2);
    story.did();
    let again = Scene::Studio(ForStudio::InsertAgain);
    story.desk.engine_shows(again, cx);
    assert_eq!(story.engine().inserted.take().len(), 1);
    let did = story.did();
    assert!(did.contains(&format!("finished {newest}")), "{did:?}");
}

/// As long as the library is open, the person reads the numbers there.
#[gpui::test]
fn a_number_means_the_card_that_has_it(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    for _ in 0..3 {
        story.takes("", cx);
    }
    let ids: Vec<Id> = {
        let mut cards = story.pictures().cards.lock().unwrap();
        for card in [1, 3] {
            cards[card].own_words.push("tax".into());
        }
        cards.iter().map(|card| card.id.clone()).collect()
    };
    let adds = |number: usize, cx: &mut TestAppContext| {
        let comes_to_front =
            |_: &mut PhotoWindow, window: &mut Window, _: &mut Context<_>| window.activate_window();
        Story::window(cx).update(cx, comes_to_front).unwrap();
        story.did();
        let says = story.hears(&format!("add picture {number}"), cx);
        let did = story.did();
        let which = ids
            .iter()
            .position(|id| did.contains(&format!("finished {id}")));
        (which, says)
    };
    assert_eq!(adds(2, cx), (Some(1), String::new()));
    let tax = Search {
        words: vec!["tax".into()],
        ..Search::default()
    };
    story.finds(Does::Show(tax), cx);
    assert_eq!(adds(2, cx), (Some(3), String::new()));
    let (which, says) = adds(3, cx);
    assert!(
        which.is_none() && says.contains("no such picture"),
        "{says}"
    );
    let close =
        |_: &mut LibraryWindow, window: &mut Window, _: &mut Context<_>| window.remove_window();
    Story::library(cx).unwrap().update(cx, close).unwrap();
    cx.run_until_parked();
    assert_eq!(adds(3, cx), (Some(2), String::new()));
}

/// Whoever looks for pictures sees them as they are now.
#[gpui::test]
fn the_library_shows_at_once_what_was_done_in_the_editor(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    for _ in 0..2 {
        story.hears_by_mouse("put an arrow on Save", cx);
        story.desk.pictures.did();
        story.finds(Does::Show(Search::default()), cx);
        let did = story.desk.pictures.did();
        let left = did.iter().position(|it| it.starts_with("leave"));
        let after = &did[left.expect("it was kept")..];
        let small = format!("small {}", story.first());
        assert!(after.contains(&small), "{after:?}");
    }
}

/// Nobody could keep anything of it any more. It comes back as it was.
#[gpui::test]
fn the_editor_closes_when_its_picture_is_deleted(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    let id = story.first();
    assert_eq!(story.finds(Does::Delete(newest()), cx), "Deleted");
    assert!(Story::windows(cx).is_empty());
    assert_eq!(story.lines(cx), "Deleted", "and nothing about the editor");
    assert!(
        story
            .desk
            .studio
            .update(cx, |studio, cx| studio.press(Action::Undo, cx))
    );
    cx.run_until_parked();
    story.opens(&id, cx);
    assert_eq!(story.marks(cx), ["Hide Black out"]);
}

/// Both windows show the same small pictures, and the one that changed looks different in both.
#[gpui::test]
fn each_window_follows_the_other(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let first = story.first();
    story.finds(Does::Show(Search::default()), cx);
    assert!(Story::library(cx).is_some());
    story.desk.pictures.did();
    story.hears_by_mouse("hide the price", cx);
    story
        .desk
        .studio
        .update(cx, |studio, cx| studio.keeps(cx))
        .detach();
    cx.run_until_parked();
    let did = story.desk.pictures.did();
    let left = did.iter().position(|it| it.starts_with("leave"));
    let after = &did[left.expect("it was kept")..];
    let small = after.iter().filter(|it| **it == format!("small {first}"));
    assert_eq!(small.count(), 2, "once for each window: {after:?}");

    // The first one is no longer in the window when it is kept, and the row still shows how it is now.
    story.hears_by_mouse("put an arrow on Save", cx);
    story.desk.pictures.did();
    story.takes("", cx);
    let did = story.desk.pictures.did();
    let left = did.iter().position(|it| it.starts_with("leave"));
    let after = &did[left.expect("it was kept")..];
    assert!(after.contains(&format!("small {first}")), "{after:?}");
    assert_eq!(story.row(cx), 2);

    let delete = Which::Found(Search {
        words: vec!["Our cabin".into()],
        most: Some(1),
        ..Search::default()
    });
    let newest = story.pictures().cards.lock().unwrap()[0].id.clone();
    assert_ne!(newest, first);
    story.opens(&first, cx);
    story.finds(Does::Delete(delete), cx);
    assert_eq!(story.row(cx), 1, "the deleted one is gone");
}

/// What the library does with the picture in front of the person. An AI that knows only the editor cannot.
#[gpui::test]
fn what_the_library_does_can_be_said_to_the_open_picture(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.did();
    story.engine().submitted.take();
    story.hears("add the word tax to it", cx);
    assert!(story.marks(cx).is_empty(), "nobody wants to write that");
    let has = |it: &Story, word: &str| {
        let cards = it.pictures().cards.lock().unwrap();
        cards
            .iter()
            .any(|card| card.own_words.iter().any(|own| own == word))
    };
    assert!(has(&story, "tax"));
    story.hears("take the word tax off it", cx);
    assert!(!has(&story, "tax"));
    story.hears("show it in the folder", cx);
    assert!(story.did().iter().any(|it| it.starts_with("show")));
    story.hears("hide the price", cx);
    for words in ["delete this picture", "delete the picture"] {
        story.hears(words, cx);
        assert!(story.pictures().cards.lock().unwrap().is_empty(), "{words}");
        assert!(Story::windows(cx).is_empty(), "{words}");
        story.desk.hears("undo that", cx);
        let id = story.pictures().cards.lock().unwrap()[0].id.clone();
        story.opens(&id, cx);
        assert_eq!(story.marks(cx), ["Hide Black out"], "{words}");
    }
    assert!(story.engine().orders.borrow().is_empty());
    assert_eq!(story.engine().submitted.take(), Vec::<String>::new());
}

/// It says which one, wherever somebody is.
#[gpui::test]
fn a_picture_that_is_named_is_not_for_the_editor(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let words = "delete my last picture";
    assert!(
        !story
            .desk
            .studio
            .update(cx, |it, cx| it.editor_hears(&words.into(), cx))
    );
}
