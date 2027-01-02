//! Nothing that the person did with a picture is ever lost, and nobody asks them about it.

use super::keep::{AT_THE_LATEST, PAUSE};
use super::*;
use crate::studio::Pictures;
use openctrl_core::editor::Order;
use openctrl_picture::{Editor, Letters, write_styles};
use std::sync::atomic::Ordering;

fn waits(time: Duration, cx: &mut TestAppContext) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

fn left(story: &Story) -> Vec<String> {
    let mut did = story.did();
    did.retain(|it| it.starts_with("leave"));
    did
}

/// A crash then costs no more than the last moments.
#[gpui::test]
fn in_a_pause_the_picture_is_kept(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    waits(PAUSE * 3, cx);
    assert!(left(&story).is_empty(), "nothing has changed");
    story.hears("hide the price", cx);
    assert!(left(&story).is_empty(), "they may go on at once");
    waits(PAUSE * 3, cx);
    let did = left(&story);
    assert_eq!(did.len(), 1, "{did:?}");
    assert!(did[0].ends_with("with 1 marks"));
    waits(PAUSE * 3, cx);
    assert!(left(&story).is_empty(), "once is enough");
    // Whoever makes no pause does not lose everything either.
    for _ in 0..AT_THE_LATEST {
        story.hears("put an arrow on Save", cx);
        waits(PAUSE, cx);
    }
    assert!(!left(&story).is_empty());
}

/// Otherwise a slide would show what was hidden a moment ago.
#[gpui::test]
fn whoever_needs_it_before_the_pause_gets_it_as_it_is(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let pictures = story.desk.pictures.clone();
    let behind = || pictures.behind.lock().unwrap().len();
    waits(PAUSE * 3, cx);
    assert_eq!(behind(), 0);
    story.hears("hide the price", cx);
    assert_eq!(behind(), 1, "others have to wait");
    story.hears("put an arrow on Save", cx);
    assert!(left(&story).is_empty());
    story.hears("make a presentation with my last picture", cx);
    assert_eq!(left(&story).len(), 1, "it is kept at once");
    assert_eq!(behind(), 0);
    story.hears("hide the price", cx);
    assert_eq!(behind(), 1);
    story.closes_window(cx);
    assert_eq!(behind(), 0);
}

#[gpui::test]
fn closing_by_mouse_keeps_it_and_says_nothing(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story.closes_window(cx);
    assert_eq!(left(&story).len(), 1);
    assert_eq!(story.lines(cx), "");
    assert!(!cx.has_pending_prompt(), "nobody asks");
}

/// It lets go of one thing after the other, but never of the picture.
#[gpui::test]
fn escape_closes_nothing(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    let window = Story::window(cx).into();
    cx.simulate_keystrokes(window, "escape escape escape escape");
    assert_eq!(story.marks(cx), ["Hide Black out"]);
}

#[gpui::test]
fn what_was_closed_can_be_opened_again(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story.hears("close it", cx);
    assert!(Story::windows(cx).is_empty());
    let back = |cx: &mut TestAppContext| {
        let press = |studio: &mut Studio, cx: &mut Context<Studio>| studio.press(Action::Undo, cx);
        story.desk.studio.update(cx, press)
    };
    assert!(back(cx));
    cx.run_until_parked();
    assert_eq!(story.marks(cx), ["Hide Black out"]);
    // The same by voice, with the words on the button.
    story.hears("close it", cx);
    story.desk.hears("open again", cx);
    assert_eq!(story.marks(cx), ["Hide Black out"]);
}

/// Also after it was closed, and however often: what was cut off or covered is only put aside.
#[gpui::test]
fn what_is_opened_again_goes_back_to_how_it_was_taken(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("crop it to the price", cx);
    story.hears("hide the price", cx);
    let cropped = story.sheet(cx).ground.width();
    assert!(cropped < 400, "{cropped}");
    for _ in 0..2 {
        story.hears("close it", cx);
        story.desk.hears("open again", cx);
        assert_eq!(story.sheet(cx).ground.width(), cropped);
    }
    story.hears("back to the original", cx);
    assert_eq!(story.sheet(cx).ground.width(), 400, "{}", story.lines(cx));
    assert!(story.marks(cx).is_empty());
    story.hears("undo", cx);
    assert_eq!(story.sheet(cx).ground.width(), cropped);
}

/// It was saved as a file long ago, and its original is gone. Then it is opened as it is.
#[gpui::test]
fn a_picture_without_its_original_can_be_opened(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story.hears("close it", cx);
    story.pictures().originals.lock().unwrap().clear();
    story.desk.hears("open again", cx);
    assert_eq!(story.marks(cx), ["Hide Black out"]);
}

#[gpui::test]
fn another_picture_takes_the_place_of_the_first(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story.takes("", cx);
    assert!(story.marks(cx).is_empty(), "a new one");
    let did = left(&story);
    assert_eq!(did.len(), 1, "{did:?}");
    assert!(did[0].contains("with 1 marks"));
    assert_eq!(story.pictures().cards.lock().unwrap().len(), 2);
}

/// Two at once, for example by voice and by the menu.
#[gpui::test]
fn the_last_one_counts(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.studio.update(cx, |studio, cx| {
        for more in ["hide the price", "put an arrow on Save"] {
            studio.edits(Arc::new(cabin()), more.into(), cx);
        }
    });
    cx.run_until_parked();
    let story = Story { desk };
    assert_eq!(story.marks(cx), ["Arrow Save"]);
    assert_eq!(
        story.pictures().cards.lock().unwrap().len(),
        2,
        "both are kept"
    );
}

#[gpui::test]
fn a_picture_that_cannot_be_kept_stays_until_it_can(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    *story.pictures().fails.lock().unwrap() = Some("The disk is full. Make some room.".into());
    story.closes_window(cx);
    let says = story.lines(cx);
    assert!(
        says.contains("The disk is full") && says.contains("try it again"),
        "{says}"
    );
    *story.pictures().fails.lock().unwrap() = None;
    story.did();
    story.takes("", cx);
    story.hears("hide the price", cx);
    waits(PAUSE * 3, cx);
    assert_eq!(left(&story).len(), 2, "this one and the one before");
}

/// The same with a file, and then they have to know where it is.
#[gpui::test]
fn a_file_that_is_saved_later_is_told(cx: &mut TestAppContext) {
    let story = Story {
        desk: Desk::new(cx),
    };
    story.desk.studio.update(cx, |studio, cx| {
        studio.opens_file(PathBuf::from("our map.png"), cx);
    });
    cx.run_until_parked();
    story.hears("put an arrow on Save", cx);
    *story.pictures().fails.lock().unwrap() = Some("The disk is full. Make some room.".into());
    story.closes_window(cx);
    assert!(story.lines(cx).contains("The disk is full"));
    *story.pictures().fails.lock().unwrap() = None;
    story.takes("", cx);
    story.hears("hide the price", cx);
    assert!(!story.lines(cx).starts_with("Saved as"));
    waits(PAUSE * 3, cx);
    assert!(story.lines(cx).starts_with("Saved as"));
}

/// It is opened again before that. Nothing was changed then, and still the library does not have it.
#[gpui::test]
fn what_could_not_be_kept_stays_so_when_it_is_opened_again(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story.pictures().is_full.store(true, Ordering::Relaxed);
    story.hears("close it", cx);
    let id = story.pictures().cards.lock().unwrap()[0].id.clone();
    story.opens(&id, cx);
    assert_eq!(story.marks(cx), ["Hide Black out"]);
    story.pictures().is_full.store(false, Ordering::Relaxed);
    story.did();
    story.closes_window(cx);
    let did = left(&story);
    assert_eq!(did, [format!("leave {id} with 1 marks")]);
    story.opens(&id, cx);
    assert_eq!(story.marks(cx), ["Hide Black out"]);
}

/// Somebody closes it and opens it again at once, while the disk is still at work, and then that fails.
#[gpui::test]
fn a_picture_on_its_way_to_the_library_opens_as_it_was_left(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    let id = story.pictures().cards.lock().unwrap()[0].id.clone();
    story.pictures().is_full.store(true, Ordering::Relaxed);
    story.desk.studio.update(cx, |studio, cx| {
        let (desk, sheet) = studio.on_desk(cx).unwrap();
        studio.window_closed(&desk, sheet, cx);
        studio.opens_kept(id.clone(), cx);
    });
    cx.run_until_parked();
    assert!(
        story
            .desk
            .studio
            .read_with(cx, |studio, cx| studio.on_desk(cx))
            .is_some_and(|(_, sheet)| sheet.marks.len() == 1)
    );
}

/// "Undo" came while the state before was on its way to the library. Then that one is the older one.
#[gpui::test]
fn the_library_ends_with_what_was_there_last(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    waits(PAUSE * 3, cx);
    let hidden = story.sheet(cx);
    let id = story.pictures().cards.lock().unwrap()[0].id.clone();
    story.desk.studio.update(cx, |studio, cx| {
        let (desk, _) = studio.on_desk(cx).unwrap();
        let without = Sheet {
            marks: Vec::new(),
            ..hidden.clone()
        };
        studio.leaves(&desk, without, cx).detach();
        studio.leaves(&desk, hidden, cx).detach();
    });
    cx.run_until_parked();
    let last = story.pictures().open(&id).unwrap();
    assert_eq!(last.marks.len(), 1);
}

/// The first step fails already, so there is no place for it yet.
#[gpui::test]
fn a_new_picture_opens_also_if_it_cannot_be_kept(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    *desk.pictures.fails.lock().unwrap() = Some("The disk is full. Make some room.".into());
    let story = Story { desk };
    story.takes("", cx);
    assert_eq!(story.lines(cx), "The disk is full. Make some room.");
    story.hears("hide the price", cx);
    *story.pictures().fails.lock().unwrap() = None;
    story.did();
    story.closes_window(cx);
    let did = story.did();
    assert_eq!(did[0], "keep");
    assert!(did[1].starts_with("leave"), "{did:?}");
}

#[gpui::test]
fn the_app_ends_only_after_everything_is_kept(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story.did();
    let ends = story.desk.studio.update(cx, |studio, cx| studio.ends(cx));
    cx.run_until_parked();
    assert!(ends.is_ready());
    let did = story.did();
    assert!(did.contains(&"ends".into()));
    assert!(did.iter().any(|it| it.starts_with("leave")), "{did:?}");
    // The system says it once more, and there is nothing left to do.
    let ends = story.desk.studio.update(cx, |studio, cx| studio.ends(cx));
    cx.run_until_parked();
    assert!(ends.is_ready() && story.did().is_empty());
}

/// It is not in the library, and the file itself stays as it was.
#[gpui::test]
fn a_changed_file_is_saved_as_a_new_one(cx: &mut TestAppContext) {
    let story = Story {
        desk: Desk::new(cx),
    };
    let opens = |cx: &mut TestAppContext| {
        story.desk.studio.update(cx, |studio, cx| {
            studio.opens_file(PathBuf::from("our map.png"), cx);
        });
        cx.run_until_parked();
    };
    opens(cx);
    story.closes_window(cx);
    assert_eq!(story.did(), ["open a file", "rests"], "nobody changed it");
    opens(cx);
    story.hears("put an arrow on Save", cx);
    story.closes_window(cx);
    let did = story.did();
    assert!(did[1].starts_with("save 200 x 100"), "{did:?}");
    assert!(story.lines(cx).starts_with("Saved as"));
    assert!(story.pictures().cards.lock().unwrap().is_empty());
    opens(cx);
    story.hears("put an arrow on Save", cx);
    story.hears("save it", cx);
    story.did();
    story.closes_window(cx);
    assert_eq!(story.did(), ["rests"], "they have saved it already");
}

/// The library does not have it, so there is nothing to keep for that. A file from the middle of the work could show what is hidden a
/// moment later, and nobody would know of it.
#[gpui::test]
fn looking_at_the_library_saves_no_file(cx: &mut TestAppContext) {
    let story = Story {
        desk: Desk::new(cx),
    };
    story.desk.studio.update(cx, |studio, cx| {
        studio.opens_file(PathBuf::from("our map.png"), cx);
    });
    cx.run_until_parked();
    story.hears_by_mouse("put an arrow on Save", cx);
    let look = openctrl_core::album::read("show my pictures").unwrap();
    for _ in 0..2 {
        let look = look.clone();
        story
            .desk
            .studio
            .update(cx, |studio, cx| studio.finds(look, cx));
        cx.run_until_parked();
    }
    story.hears_by_mouse("hide the top left corner", cx);
    story.closes_window(cx);
    let did = story.did();
    let saves = did.iter().filter(|it| it.starts_with("save"));
    assert_eq!(saves.count(), 1, "{did:?}");
    assert!(story.lines(cx).starts_with("Saved as"));
}

#[gpui::test]
fn what_cannot_be_opened_is_told(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("open my picture", cx);
    let id = Id::read("20270101-104207-9").unwrap();
    desk.studio
        .update(cx, |studio, cx| studio.opens_kept(id, cx));
    cx.run_until_parked();
    assert_eq!(
        desk.line(cx),
        "This picture is not in your pictures any more."
    );
    assert!(Story::windows(cx).is_empty());
}

#[gpui::test]
fn a_fault_in_the_library_does_not_keep_the_window_away(cx: &mut TestAppContext) {
    let story = Story {
        desk: Desk::new(cx),
    };
    story.pictures().has_a_fault.store(true, Ordering::Relaxed);
    story.takes("", cx);
    assert_eq!(story.lines(cx), crate::studio::A_FAULT);
    story.hears("hide the price", cx);
    assert_eq!(story.marks(cx).len(), 1, "without any font");
}

/// Without that, the styles that could not be read would be gone for good.
/// Whether a new one is kept beside these, and what the person hears.
fn keeps_beside(styles: &str, cx: &mut TestAppContext) -> (bool, String) {
    let desk = Desk::new(cx);
    *desk.pictures.styles.lock().unwrap() = styles.into();
    let story = Story { desk };
    story.takes("put an arrow on Save", cx);
    let says = story.hears("save this style as Work red", cx);
    let now = story.pictures().styles.lock().unwrap().clone();
    (now != styles, says)
}

#[gpui::test]
fn styles_of_a_newer_openctrl_are_not_replaced(cx: &mut TestAppContext) {
    let (is_kept, says) = keeps_beside("openctrl styles 2\nmore", cx);
    assert!(!is_kept && says.contains("newer openctrl"), "{says}");
}

/// The library puts them aside. Otherwise nobody could ever keep a style again.
#[gpui::test]
fn damaged_styles_do_not_stand_in_the_way(cx: &mut TestAppContext) {
    let (is_kept, says) = keeps_beside("what is this", cx);
    assert!(is_kept, "{says}");
}

/// The same in the first second, while they are still being read.
#[gpui::test]
fn styles_that_are_not_read_yet_are_not_replaced(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let mut other = Editor::new(Sheet::of(&cabin()).unwrap(), Letters::none());
    other.carry_out(&Order::Take(Tool::Arrow));
    other.carry_out(&Order::KeepStyle("Work red".into()));
    let kept = write_styles(other.own_styles());
    *desk.pictures.styles.lock().unwrap() = kept.clone();
    let story = Story { desk };
    story.takes("", cx);
    story.desk.studio.update(cx, |studio, cx| {
        *studio.editor.own.borrow_mut() = Own::default(); // as before they come
        studio.in_window(cx, |photo, window, cx| {
            photo.look_again(cx);
            let orders = vec![Order::Take(Tool::Arrow), Order::KeepStyle("Mine".into())];
            photo.hear(orders, window, cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(*story.pictures().styles.lock().unwrap(), kept);
    // And afterwards it goes beside the other one.
    story.closes_window(cx);
    story.takes("put an arrow on Save", cx);
    story.hears("save this style as Mine", cx);
    let text = story.pictures().styles.lock().unwrap().clone();
    assert!(text.contains("Work red") && text.contains("Mine"), "{text}");
}
