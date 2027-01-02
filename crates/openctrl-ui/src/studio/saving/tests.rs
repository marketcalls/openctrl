//! From the word of the person to the file, with a file that is only a number.

use super::*;
use crate::studio::SaveFilm;
use crate::studio::tests::Desk;
use crate::studio::tests::films::FakeSaving;
use gpui::TestAppContext;
use openctrl_core::Action;

fn id() -> Id {
    Id::read("20270101-104200").unwrap()
}

fn saves(desk: &Desk, cx: &mut TestAppContext) {
    desk.studio.update(cx, |studio, cx| {
        studio.saves_video(id(), SaveFilm::default(), cx);
    });
    cx.run_until_parked();
}

fn now(desk: &Desk) -> Arc<FakeSaving> {
    desk.films.saving.lock().unwrap().clone().unwrap()
}

fn goes_on(cx: &mut TestAppContext) {
    cx.executor().advance_clock(LOOK_AGAIN);
    cx.run_until_parked();
}

fn is_over(desk: &Desk, made: Made, cx: &mut TestAppContext) {
    *now(desk).0.lock().unwrap() = Some(made);
    goes_on(cx);
}

fn is_any(desk: &Desk, cx: &TestAppContext) -> bool {
    desk.studio.read_with(cx, |it, _| it.savings.is_any())
}

#[gpui::test]
fn the_bar_says_how_far_it_is_and_what_came_of_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    saves(&desk, cx);
    for (progress, words) in [(0.4, "Saving, 40 percent"), (1.0, "Saving, 99 percent")] {
        *now(&desk).1.lock().unwrap() = progress;
        goes_on(cx);
        assert_eq!(desk.shown(cx), Some(how_far(words)));
    }
    let saved = "Saved as “How to book” in Movies";
    is_over(&desk, Made::Done(Ok(saved.into())), cx);
    assert_eq!(desk.line(cx), saved);
    assert!(!is_any(&desk, cx));
    saves(&desk, cx);
    is_over(&desk, Made::Done(Err("The disk is full.".into())), cx);
    assert!(matches!(desk.shown(cx), Some(Scene::Problem { .. })));
}

#[gpui::test]
fn a_word_and_the_button_stop_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    saves(&desk, cx);
    desk.hears("stop", cx);
    goes_on(cx);
    assert!(!is_any(&desk, cx));
    assert_eq!(desk.line(cx), STOPPED);
    saves(&desk, cx);
    let press = |studio: &mut Studio, cx: &mut Context<Studio>| studio.press(Action::Undo, cx);
    assert!(desk.studio.update(cx, press));
    goes_on(cx);
    assert!(!is_any(&desk, cx));
    assert!(desk.engine.submitted.borrow().is_empty());
}

/// Before the first picture of it is written, and then nobody has anything to stop yet.
#[gpui::test]
fn it_can_be_stopped_before_it_begins(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.studio.update(cx, |studio, cx| {
        studio.saves_video(id(), SaveFilm::default(), cx);
        studio.savings_stop();
    });
    cx.run_until_parked();
    assert!(!is_any(&desk, cx));
}

/// Something else stands in the bar by then. That stays, and the end is told all the same.
#[gpui::test]
fn it_does_not_take_the_bar_from_something_else(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    saves(&desk, cx);
    desk.studio
        .update(cx, |studio, cx| studio.says("Something else", cx));
    *now(&desk).1.lock().unwrap() = 0.6;
    goes_on(cx);
    assert_eq!(desk.line(cx), "Something else");
    let working = desk.works(cx);
    is_over(&desk, Made::Done(Ok("Saved".into())), cx);
    assert_eq!(desk.shown(cx), Some(working));
    desk.engine.works.set(false);
    for _ in 0..2 {
        cx.executor()
            .advance_clock(crate::studio::waiting::LOOK_AGAIN);
        cx.run_until_parked();
    }
    assert_eq!(desk.line(cx), "Saved");
}

/// Or the computer would be busy with all of them at the same time.
#[gpui::test]
fn several_are_made_one_after_the_other(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let other = Id::read("20270101-110000").unwrap();
    let both = vec![
        (id(), "How to book".into()),
        (other.clone(), "The lake".into()),
    ];
    let both_of_them = both.clone();
    desk.studio.update(cx, |studio, cx| {
        studio.saves_videos(both_of_them, SaveFilm::default(), cx);
    });
    cx.run_until_parked();
    assert_eq!(desk.films.saved.lock().unwrap().len(), 1);
    is_over(&desk, Made::Done(Err("It is damaged.".into())), cx);
    assert!(desk.line(cx).starts_with("Saving 2 of 2"));
    is_over(&desk, Made::Done(Ok("Saved".into())), cx);
    assert_eq!(
        desk.line(cx),
        "Done with 1 of 2 videos.\n“How to book”: It is damaged."
    );
    let saved = desk.films.saved.lock().unwrap();
    let ids: Vec<_> = saved.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(ids, [id(), other]);
}
