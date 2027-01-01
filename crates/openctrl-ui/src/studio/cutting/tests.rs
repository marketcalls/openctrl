//! A video of the library in the window for cutting, from the first word to the files that are closed again.

mod keeping;
mod saying;

use super::*;
use crate::engine::AboutVideo;
use crate::studio::Card;
use crate::studio::tests::Desk;
use crate::voice::Moment;
use gpui::TestAppContext;
use openctrl_core::album::Kind;
use openctrl_core::film::Millis;
use openctrl_core::{Action, ForStudio, Scene};

fn id() -> Id {
    Id::read("20270101-104200").unwrap()
}

fn other() -> Id {
    Id::read("20270101-110000").unwrap()
}

fn video(id: Id, name: &str) -> Card {
    Card {
        id,
        kind: Kind::Video,
        name: name.into(),
        app: "Browser".into(),
        taken: [2027, 1, 1, 10, 42, 0],
        own_words: Vec::new(),
        seconds: 48.0,
        is_saved: false,
        has_marks: false,
    }
}

/// With this video in the library, and its window in front.
fn opened(cx: &mut TestAppContext) -> Desk {
    let desk = Desk::new(cx);
    *desk.pictures.cards.lock().unwrap() = vec![
        video(id(), "How to book"),
        video(other(), "Way to the lake"),
    ];
    opens(&desk, id(), cx);
    desk.pictures.did();
    did(&desk);
    desk
}

fn opens(desk: &Desk, id: Id, cx: &mut TestAppContext) {
    desk.studio
        .update(cx, |studio, cx| studio.opens(ForStudio::Cut(id), cx));
    cx.run_until_parked();
}

fn is_open(desk: &Desk, cx: &TestAppContext) -> bool {
    desk.studio
        .read_with(cx, |studio, _| studio.cutting.is_open())
}

/// What the app was asked for since this was called last.
fn did(desk: &Desk) -> Vec<String> {
    std::mem::take(&mut *desk.films.did.lock().unwrap())
}

fn fails(desk: &Desk, why: Option<&str>) {
    *desk.films.fails.lock().unwrap() = why.map(String::from);
}

fn press(desk: &Desk, action: Action, cx: &mut TestAppContext) -> bool {
    let pressed = desk
        .studio
        .update(cx, |studio, cx| studio.press(action, cx));
    cx.run_until_parked();
    pressed
}

#[gpui::test]
fn what_is_said_is_cut_and_kept_and_can_be_taken_back(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.hears("cut from 12 to 18 seconds", cx);
    assert!(desk.line(cx).starts_with("Cut out from 0:12 to 0:18."));
    desk.hears("undo that", cx);
    assert_eq!(did(&desk), ["keep 1 cuts", "keep 0 cuts"]);
    desk.hears("cut from 20 to 21 seconds", cx);
    assert!(press(&desk, Action::Undo, cx), "the button does the same");
    assert_eq!(did(&desk), ["keep 1 cuts", "keep 0 cuts"]);
    assert!(desk.engine.submitted.borrow().is_empty());
    desk.hears("open the calculator", cx);
    assert_eq!(desk.engine.submitted.take(), ["open the calculator"]);
}

/// Whoever says "stop" and then "cut off everything before here" means where the word began. It plays on when they say so.
#[gpui::test]
fn a_video_stays_silent_after_somebody_spoke(cx: &mut TestAppContext) {
    let desk = opened(cx);
    let plays = || desk.films.played.lock().plays;
    desk.hears("play it", cx);
    assert!(plays());
    desk.hear(Moment::Starting, cx);
    assert!(!plays(), "they speak");
    desk.hear(Moment::Over("open the calculator".into()), cx);
    assert_eq!(desk.engine.submitted.take(), ["open the calculator"]);
    assert!(!plays());
    desk.hears("play it", cx);
    assert!(plays());
}

/// Windows deletes nothing that is still open.
#[gpui::test]
fn its_files_are_closed_before_the_recording_goes_away(cx: &mut TestAppContext) {
    let desk = opened(cx);
    let gone = desk
        .studio
        .update(cx, |studio, cx| studio.cutting_lets_go_of(&[id()], cx));
    cx.run_until_parked();
    assert!(gone.is_ready());
    assert_eq!(desk.films.played.lock().closed, 2);
    assert!(!is_open(&desk, cx));
}

/// It was just asked for, and by now it should go away.
#[gpui::test]
fn what_is_still_opening_is_closed_as_well(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let gone = desk.studio.update(cx, |studio, cx| {
        studio.opens(ForStudio::Cut(id()), cx);
        studio.cutting_lets_go_of(&[id()], cx)
    });
    assert!(!gone.is_ready());
    cx.run_until_parked();
    assert!(gone.is_ready());
    assert_eq!(desk.films.played.lock().closed, 2);
    assert!(!is_open(&desk, cx));
}

#[gpui::test]
fn why_it_does_not_open_is_said(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    fails(&desk, Some("Its files are damaged."));
    opens(&desk, id(), cx);
    assert!(!is_open(&desk, cx));
    assert!(matches!(desk.shown(cx), Some(Scene::Problem { title, .. }) if title == NOT_OPENED));
}

/// One at a time, and only the last one that was wanted.
#[gpui::test]
fn another_video_takes_its_place(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.hears("cut from 12 to 18 seconds", cx);
    desk.studio.update(cx, |studio, cx| {
        studio.opens(ForStudio::Cut(other()), cx);
        studio.opens(ForStudio::Cut(id()), cx);
        studio.opens(ForStudio::Cut(other()), cx);
    });
    cx.run_until_parked();
    let (shown, windows) = desk.studio.read_with(cx, |studio, _| {
        (studio.cutting.id.clone(), studio.cutting.window.is_some())
    });
    assert!(windows && shown == Some(other()));
    let film = |it: gpui::AnyWindowHandle| it.downcast::<FilmWindow>();
    assert_eq!(cx.windows().into_iter().filter_map(film).count(), 1);
    assert_eq!(did(&desk)[0], "keep 1 cuts");
    // What was open before is closed: two files for each, and only those of the last one are still there.
    let opened = did(&desk).len();
    assert_eq!(desk.films.played.lock().closed % 2, opened % 2);
    desk.hears("cut from 20 to 21 seconds", cx);
    assert!(desk.engine.submitted.borrow().is_empty());
}

#[gpui::test]
fn closed_by_a_word_it_can_be_opened_again(cx: &mut TestAppContext) {
    let desk = opened(cx);
    for words in ["close it", "இதை மூடு"] {
        desk.hears(words, cx);
        assert!(!is_open(&desk, cx), "{words}");
        assert_eq!(desk.line(cx), CLOSED);
        assert!(press(&desk, Action::Undo, cx));
        assert!(is_open(&desk, cx), "{words}");
    }
    assert!(desk.engine.submitted.borrow().is_empty());
}

/// The app hears of the closed window only after that.
#[gpui::test]
fn the_same_video_can_be_opened_right_after_it_was_closed(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.studio.update(cx, |studio, cx| {
        studio.in_film_window(cx, |_, window, _| window.remove_window());
        studio.opens(ForStudio::Cut(id()), cx);
    });
    cx.run_until_parked();
    assert!(is_open(&desk, cx));
    desk.hears("cut from 12 to 18 seconds", cx);
    assert_eq!(did(&desk).last().unwrap(), "keep 1 cuts");
}
