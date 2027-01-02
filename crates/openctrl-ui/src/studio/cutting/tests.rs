//! A video of the library in the window for cutting, from the first word to the files that are closed again.

mod aloud;
mod keeping;
mod saying;
mod stories;

use super::*;
use crate::engine::AboutVideo;
use crate::studio::Card;
use crate::studio::tests::{Desk, taken};
use crate::voice::Moment;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use openctrl_core::album::Kind;
use openctrl_core::film::{Changes, Millis};
use openctrl_core::{Action, ForStudio, Scene};
use openctrl_picture::Sheet;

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

/// With the mouse, in the window for cutting.
fn click(name: &'static str, cx: &mut TestAppContext) {
    let windows = cx.windows().into_iter();
    let mut films = windows.filter(|it| it.downcast::<FilmWindow>().is_some());
    let window = films.next().expect("it is open");
    let mut view = VisualTestContext::from_window(window, cx);
    let bounds = view.debug_bounds(name);
    let middle = bounds.unwrap_or_else(|| panic!("no {name}")).center();
    view.simulate_click(middle, Modifiers::default());
    cx.run_until_parked();
}

/// To read a picture can take five seconds, and it needs the whole computer. The window takes its question back when it shows another
/// moment.
#[gpui::test]
fn nobody_reads_a_picture_that_is_not_shown_any_more(cx: &mut TestAppContext) {
    let desk = opened(cx);
    let host = desk.studio.update(cx, |studio, cx| {
        let time = studio.cutting.shown;
        studio.host_of_video(&id(), time, cx)
    });
    cx.run_until_parked();
    desk.films.read.lock().unwrap().clear();
    let reads = |at| {
        let (answer, comes) = oneshot::channel();
        host.read(Millis(at), Changes::default(), answer);
        comes
    };
    drop((reads(1_000), reads(2_000)));
    let mut last = reads(3_000);
    cx.run_until_parked();
    assert_eq!(*desk.films.read.lock().unwrap(), [Millis(3_000)]);
    assert!(last.try_recv().unwrap().is_some());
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

/// Both windows have the same ones in their row, and each opens where it belongs.
#[gpui::test]
fn the_last_ones_stand_below_and_open_where_they_belong(cx: &mut TestAppContext) {
    let desk = opened(cx);
    let picture = Card {
        kind: Kind::Picture,
        seconds: 0.0,
        ..video(Id::read("20270101-120000").unwrap(), "Our cabin")
    };
    let sheet = Sheet::of(&taken()).unwrap();
    desk.pictures
        .sheets
        .lock()
        .unwrap()
        .push((picture.id.clone(), sheet));
    desk.pictures.cards.lock().unwrap().insert(0, picture);
    desk.studio
        .update(cx, |studio, cx| studio.pictures_have_changed(None, cx));
    cx.run_until_parked();
    let row = |desk: &Desk, cx: &TestAppContext| {
        desk.studio.read_with(cx, |studio, _| {
            let now = [2027, 1, 1, 12, 30, 0];
            let row = studio.last.borrow().row(Some(&id()), &now);
            let row = row.into_iter();
            row.map(|it| (it.name, it.length, it.open))
                .collect::<Vec<_>>()
        })
    };
    let long = || Some("0:48".to_owned());
    assert_eq!(
        row(&desk, cx),
        [
            ("Our cabin".into(), None, false),
            ("How to book".into(), long(), true),
            ("Way to the lake".into(), long(), false),
        ]
    );
    click("Way to the lake, Today, 10:42, 0:48 long", cx);
    assert_eq!(did(&desk), [format!("open {}", other())]);
    click("Our cabin, Today, 10:42", cx);
    let windows = cx.windows().into_iter();
    let editors = windows.filter(|it| it.downcast::<crate::photo::PhotoWindow>().is_some());
    assert_eq!(editors.count(), 1);
}

/// What openctrl does without an AI everywhere else is about the video here, if it is about a video at all.
#[gpui::test]
fn everyday_words_are_about_the_video_and_a_sum_is_a_sum(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    opens(&desk, id(), cx);
    desk.hears("continue playing", cx);
    assert!(desk.films.played.lock().plays);
    desk.hears("stop the video", cx);
    assert!(!desk.films.played.lock().plays);
    assert!(desk.engine.submitted.borrow().is_empty());
    desk.hears("12 plus 30", cx);
    assert_eq!(desk.engine.submitted.take(), ["12 plus 30"]);
    assert!(is_open(&desk, cx));
}
