//! A video of the library in the window for cutting, from the first word to the files that are closed again.

use super::*;
use crate::engine::AboutVideo;
use crate::studio::tests::Desk;
use crate::voice::Moment;
use gpui::TestAppContext;
use openctrl_core::film::{Millis, Part};
use openctrl_core::{ForStudio, Scene};

fn id() -> Id {
    Id::read("20270101-104200").unwrap()
}

fn opens(desk: &Desk, cx: &mut TestAppContext) {
    desk.studio
        .update(cx, |studio, cx| studio.opens(ForStudio::Cut(id()), cx));
    cx.run_until_parked();
    desk.films.did.lock().unwrap().clear();
}

fn is_open(desk: &Desk, cx: &TestAppContext) -> bool {
    desk.studio
        .read_with(cx, |studio, _| studio.cutting.is_open())
}

#[gpui::test]
fn what_is_said_is_cut_and_kept_and_can_be_taken_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    opens(&desk, cx);
    desk.hears("cut from 12 to 18 seconds", cx);
    desk.hears("undo that", cx);
    assert_eq!(
        *desk.films.did.lock().unwrap(),
        ["keep 1 cuts", "keep 0 cuts"]
    );
    assert!(desk.engine.submitted.borrow().is_empty());
    desk.hears("open the calculator", cx);
    assert_eq!(desk.engine.submitted.take(), ["open the calculator"]);
}

/// Hidden means gone, so nothing may be made of what was there before.
#[gpui::test]
fn nothing_is_made_of_changes_that_could_not_be_kept(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    opens(&desk, cx);
    *desk.films.fails.lock().unwrap() = Some("The disk is full.".into());
    desk.hears("cut from 12 to 18 seconds", cx);
    desk.hears("save it", cx);
    assert_eq!(*desk.films.did.lock().unwrap(), ["keep 1 cuts"]);
    *desk.films.fails.lock().unwrap() = None;
    desk.hears("cut from 20 to 21 seconds", cx);
    desk.hears("save it", cx);
    let did = desk.films.did.lock().unwrap().clone();
    assert_eq!(did[1..], ["keep 2 cuts", "save"]);
}

#[gpui::test]
fn the_ai_is_asked_about_the_moment_in_which_they_spoke(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    opens(&desk, cx);
    desk.films.played.lock().time = Millis(12_000);
    desk.hears("make the boring part before this shorter somehow", cx);
    let asked = desk.engine.videos.take();
    let [AboutVideo::Orders(asked)] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(asked.seen.here.0, 12_000);
    desk.films.played.lock().time = Millis(30_000);
    let orders = ForStudio::OrdersForVideo("cut out from 2 seconds before here to here".into());
    desk.engine_shows(Scene::Studio(orders), cx);
    let played = desk.films.played.lock();
    let cuts = &played.changes.as_ref().unwrap().cuts;
    assert_eq!(cuts[0].part, Part::between(Millis(10_000), Millis(12_000)));
}

/// It is silent while they speak, and then it plays on unless they wanted something from it.
#[gpui::test]
fn a_video_is_silent_only_as_long_as_somebody_speaks(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    opens(&desk, cx);
    let plays = || desk.films.played.lock().plays;
    desk.hears("play it", cx);
    assert!(plays());
    desk.hear(Moment::Starting, cx);
    assert!(!plays(), "they speak");
    desk.hear(Moment::Over("open the calculator".into()), cx);
    assert_eq!(desk.engine.submitted.take(), ["open the calculator"]);
    assert!(plays(), "that was for somebody else");
    desk.hear(Moment::Starting, cx);
    desk.hear(Moment::Over("pause".into()), cx);
    assert!(!plays(), "they wanted that");
}

/// Windows deletes nothing that is still open.
#[gpui::test]
fn its_files_are_closed_before_the_recording_goes_away(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    opens(&desk, cx);
    let gone = desk
        .studio
        .update(cx, |studio, cx| studio.cutting_lets_go_of(&[id()], cx));
    cx.run_until_parked();
    assert!(gone.is_ready());
    assert_eq!(desk.films.played.lock().closed, 2);
    assert!(!is_open(&desk, cx));
}

#[gpui::test]
fn why_it_does_not_open_is_said(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    *desk.films.fails.lock().unwrap() = Some("Its files are damaged.".into());
    opens(&desk, cx);
    assert!(!is_open(&desk, cx));
    assert!(matches!(desk.shown(cx), Some(Scene::Problem { title, .. }) if title == NOT_OPENED));
}

/// What openctrl does without an AI everywhere else is about the video here, if it is about a video at all.
#[gpui::test]
fn everyday_words_are_about_the_video_and_a_sum_is_a_sum(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    opens(&desk, cx);
    desk.hears("continue playing", cx);
    assert!(desk.films.played.lock().plays);
    desk.hears("stop the video", cx);
    assert!(!desk.films.played.lock().plays);
    assert!(desk.engine.submitted.borrow().is_empty());
    desk.hears("12 plus 30", cx);
    assert_eq!(desk.engine.submitted.take(), ["12 plus 30"]);
    assert!(is_open(&desk, cx));
}
