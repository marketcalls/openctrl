//! Whoever hides something may want nothing of it to be left. Then the window may not know it any longer either.

use super::*;
use crate::studio::tests::FORGOTTEN;

/// Where the price stands.
const PRICE: (u32, u32) = (240, 30);
const GROUND: [u8; 3] = [200, 210, 220];

fn price_of(sheet: &Sheet) -> [u8; 3] {
    let pixel = sheet.ground.pixel(PRICE.0, PRICE.1).unwrap();
    [pixel.red(), pixel.green(), pixel.blue()]
}

/// Nowhere in the library, and not in the window.
#[track_caller]
fn is_forgotten(story: &Story, cx: &mut TestAppContext) {
    for kept in [&story.pictures().sheets, &story.pictures().originals] {
        for (_, sheet) in kept.lock().unwrap().iter() {
            assert_ne!(price_of(sheet), GROUND);
        }
    }
    if !Story::windows(cx).is_empty() {
        assert_ne!(price_of(&story.sheet(cx)), GROUND);
    }
}

#[gpui::test]
fn the_original_goes_for_good(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("put an arrow on Save", cx);
    story.hears("hide the price", cx);
    assert_eq!(price_of(&story.sheet(cx)), GROUND, "only covered");
    assert_eq!(story.hears("forget the original", cx), FORGOTTEN);
    is_forgotten(&story, cx);
    assert!(story.marks(cx).is_empty(), "they are in the picture now");
    let flat = story.sheet(cx);
    for back in ["undo", "redo", "back to the original"] {
        story.hears(back, cx);
        assert_eq!(story.sheet(cx).ground.data(), flat.ground.data(), "{back}");
    }
    // It is a picture as any other, and the mouse has no button that could bring it back.
    let back = |studio: &mut Studio, cx: &mut Context<Studio>| studio.press(Action::Undo, cx);
    assert!(!story.desk.studio.update(cx, back));
    story.hears("put an arrow on Save", cx);
    story.hears("close it", cx);
    story.desk.hears("open again", cx);
    assert_eq!(story.marks(cx).len(), 1);
    is_forgotten(&story, cx);
}

/// What they do in the same moment is neither lost, nor does it bring the original back into the library. Whatever the moment is:
/// each round goes on a little later than the one before, until everything was over by then.
#[gpui::test]
fn who_goes_on_meanwhile_loses_nothing(cx: &mut TestAppContext) {
    let story = Story {
        desk: Desk::new(cx),
    };
    for closes in [false, true] {
        let mut later = 0;
        while goes_on_after(&story, later, closes, cx) {
            later += 1;
            assert!(later < 1_000, "it never ends");
        }
        assert!(later > 10, "nobody was quick enough: {later}");
    }
}

/// Whether something was still going on after so many pieces of work.
fn goes_on_after(story: &Story, pieces: usize, closes: bool, cx: &mut TestAppContext) -> bool {
    story.takes("", cx);
    story.hears("hide the price", cx);
    let hears = |words: &str, cx: &mut TestAppContext| {
        let wish = Wish::from(words);
        let hear = |studio: &mut Studio, cx: &mut Context<Studio>| studio.hear(&wish, cx);
        assert!(story.desk.studio.update(cx, hear), "{words}");
    };
    hears("forget the original", cx);
    let goes_on = (0..pieces).all(|_| cx.executor().tick());
    hears("put an arrow on Save", cx);
    if closes {
        // Not yet to the end, as with a click in the same moment.
        let close = |_: &mut PhotoWindow, window: &mut Window, _: &mut Context<PhotoWindow>| {
            window.remove_window();
        };
        Story::window(cx).update(cx, close).unwrap();
    }
    cx.run_until_parked();
    is_forgotten(story, cx);
    let now = if closes {
        let id = story.pictures().cards.lock().unwrap()[0].id.clone();
        let sheets = story.pictures().sheets.lock().unwrap();
        sheets.iter().find(|(it, _)| *it == id).unwrap().1.clone()
    } else {
        story.sheet(cx)
    };
    let drawn = crate::studio::Left::drawn(now, &crate::studio::tests::letters(), |_| None);
    let picture = drawn.finished.picture;
    let changed = |x: u32, y: u32| {
        let pixel = picture.pixel(x, y).unwrap();
        [pixel.red(), pixel.green(), pixel.blue()] != GROUND
    };
    let around_save = (280..400).any(|x| (200..300).any(|y| changed(x, y)));
    assert!(
        around_save,
        "the arrow is gone after {pieces}, closes: {closes}"
    );
    if !closes {
        story.closes_window(cx);
        is_forgotten(story, cx);
    }
    goes_on
}

/// If the library could not do it, nothing is lost and the person knows.
#[gpui::test]
fn what_did_not_work_changes_nothing(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    story
        .pictures()
        .is_full
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let says = story.hears("forget the original", cx);
    assert!(says.contains("disk is full"), "{says}");
    story
        .pictures()
        .is_full
        .store(false, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(story.marks(cx), ["Hide Black out"]);
    story.hears("undo", cx);
    assert!(story.marks(cx).is_empty());
    story.hears("close it", cx);
    let originals = story.pictures().originals.lock().unwrap();
    assert_eq!(price_of(&originals[0].1), GROUND);
}

#[gpui::test]
fn a_file_of_the_person_stays_as_it_is(cx: &mut TestAppContext) {
    let story = Story {
        desk: Desk::new(cx),
    };
    story.desk.studio.update(cx, |studio, cx| {
        studio.opens_file("Our cabin.png".into(), cx);
    });
    cx.run_until_parked();
    let says = story.hears("forget the original", cx);
    assert!(says.contains("file of yours"), "{says}");
    let did = story.did();
    assert!(!did.iter().any(|it| it.starts_with("forget")), "{did:?}");
}
