//! Hidden means gone, so nothing may be made of a video as it was before, and nothing that the person did may be lost.

use super::*;
use crate::film::tests::Plays;
use std::sync::atomic::Ordering;

#[gpui::test]
fn nothing_is_made_of_changes_that_could_not_be_kept(cx: &mut TestAppContext) {
    let desk = opened(cx);
    fails(&desk, Some("The disk is full."));
    desk.hears("cut from 12 to 18 seconds", cx);
    assert!(desk.line(cx).contains("I keep it here"));
    for words in ["save it", "copy it", "insert it", "send it to Mara"] {
        desk.hears_by_itself(words, cx);
        assert!(desk.line(cx).contains("what you have hidden"), "{words}");
    }
    let only_tried = did(&desk).iter().all(|it| it == "keep 1 cuts");
    assert!(only_tried && desk.engine.videos.borrow().is_empty());
    fails(&desk, None);
    desk.hears_by_itself("save it", cx);
    assert_eq!(did(&desk), ["keep 1 cuts", "save"]);
}

#[gpui::test]
fn what_could_not_be_kept_is_there_when_it_is_opened_again(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.films.is_full.store(true, Ordering::Relaxed);
    desk.hears("cut from 12 to 18 seconds", cx);
    desk.hears("close it", cx);
    assert!(
        desk.line(cx).contains("I keep it here"),
        "not only that it is closed"
    );
    *desk.films.played.lock() = Plays::default();
    opens(&desk, id(), cx);
    let cuts = |desk: &Desk| {
        desk.films
            .played
            .lock()
            .changes
            .as_ref()
            .unwrap()
            .cuts
            .len()
    };
    assert_eq!(cuts(&desk), 1, "it is played without that part");
    desk.hears_by_itself("cut from 20 to 21 seconds", cx);
    assert_eq!(cuts(&desk), 2);
    desk.hears_by_itself("undo", cx);
    desk.hears_by_itself("undo", cx);
    assert_eq!(cuts(&desk), 0, "the steps are there as well");
}

/// The next one that works takes the others along.
#[gpui::test]
fn it_is_tried_again_with_the_next_change(cx: &mut TestAppContext) {
    let desk = opened(cx);
    fails(&desk, Some("The disk is full."));
    desk.hears("cut from 12 to 18 seconds", cx);
    fails(&desk, None);
    opens(&desk, other(), cx);
    desk.hears("cut from 20 to 21 seconds", cx);
    let left = |studio: &mut Studio, cx: &mut Context<Studio>| studio.videos_keep_first(cx);
    let left = desk.studio.update(cx, left);
    cx.run_until_parked();
    did(&desk);
    assert!(futures::executor::block_on(left).is_empty());
    desk.studio.update(cx, left_over).detach();
    cx.run_until_parked();
    assert!(did(&desk).is_empty(), "all of it is written down");
}

fn left_over(studio: &mut Studio, cx: &mut Context<Studio>) -> Task<Vec<Id>> {
    studio.videos_keep_first(cx)
}

/// Before that, the recorder ends what it is doing.
#[gpui::test]
fn before_openctrl_ends_the_last_change_is_kept(cx: &mut TestAppContext) {
    let desk = opened(cx);
    fails(&desk, Some("The disk is full."));
    desk.hears("cut from 12 to 18 seconds", cx);
    fails(&desk, None);
    did(&desk);
    let ends = desk.studio.update(cx, |studio, cx| studio.keeps(cx));
    cx.run_until_parked();
    assert!(ends.is_ready());
    assert_eq!(did(&desk), ["keep 1 cuts", "end"]);
}
