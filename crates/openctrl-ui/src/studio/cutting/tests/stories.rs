//! Whole stories: from the end of a recording to the file and the closed window, by voice and typed. Nothing in between
//! sends the person from one to the other.

use super::saying::{hidden, something_to_read};
use super::*;
use crate::studio::tests::films::{FakeFilm, usual};
use crate::studio::{Became, Made};
use openctrl_core::film::By;
use openctrl_core::film::Moment::At;
use openctrl_core::film::{Changes, End, Order, Stretch};
use std::sync::Arc;
use std::time::Duration;

/// Longer than anything here waits before it looks again.
const A_MOMENT: Duration = Duration::from_millis(250);
const SAVED: &str = "Saved as “How to book” in Movies";

fn goes_on(cx: &mut TestAppContext) {
    cx.executor().advance_clock(A_MOMENT);
    cx.run_until_parked();
}

/// A recording has just ended, and the bar says so.
fn recorded(cx: &mut TestAppContext) -> Desk {
    let desk = Desk::new(cx);
    *desk.pictures.cards.lock().unwrap() = vec![video(id(), "How to book")];
    something_to_read(&desk);
    let film: Arc<FakeFilm> = desk.films.records(usual());
    cx.run_until_parked();
    *film.became.lock().unwrap() = Some(Became::Kept {
        id: id(),
        length: Millis(48_000),
        end: End::Stopped,
    });
    goes_on(cx);
    let Some(Scene::Offer { text, buttons }) = desk.shown(cx) else {
        panic!("nobody hears of it");
    };
    assert_eq!((&*text, &*buttons[1]), ("Video kept, 0:48", "Open it"));
    desk
}

fn changes(desk: &Desk) -> Changes {
    desk.films.played.lock().changes.clone().unwrap_or_default()
}

/// The bar says how far it is.
fn saves(desk: &Desk, cx: &mut TestAppContext) {
    let saving = desk.films.saving.lock().unwrap().clone().unwrap();
    *saving.1.lock().unwrap() = 0.4;
    goes_on(cx);
    let Some(Scene::Done { text, undo, .. }) = desk.shown(cx) else {
        panic!("{:?}", desk.shown(cx));
    };
    assert_eq!(
        (&*text, undo.as_deref()),
        ("Saving, 40 percent", Some("Stop"))
    );
}

/// It went on without the window.
fn is_saved(desk: &Desk, cx: &mut TestAppContext) {
    let saving = desk.films.saving.lock().unwrap().clone().unwrap();
    *saving.0.lock().unwrap() = Some(Made::Done(Ok(SAVED.into())));
    goes_on(cx);
    assert_eq!(desk.line(cx), SAVED);
}

type Says = fn(&Desk, &str, &mut TestAppContext);

/// The sentences are those of one language, in this order.
fn is_cut(says: Says, words: [&str; 7], cx: &mut TestAppContext) {
    let desk = recorded(cx);
    let says = |words: &str, cx: &mut TestAppContext| says(&desk, words, cx);
    let [opens, goes, starts, cuts, hides, stays, closes] = words;
    says(opens, cx);
    assert!(is_open(&desk, cx));
    says(goes, cx);
    says(starts, cx);
    assert_eq!(changes(&desk).start, Millis(5_000));
    says(cuts, cx);
    assert!(desk.line(cx).starts_with("Cut out from 0:12 to 0:18."));
    assert_eq!(changes(&desk).cuts.len(), 1);
    says(hides, cx);
    assert_eq!(hidden(&desk).len(), 1);
    says("undo", cx);
    assert!(hidden(&desk).is_empty(), "only the last step");
    assert_eq!(changes(&desk).cuts.len(), 1);
    says(stays, cx);
    saves(&desk, cx);
    says(closes, cx);
    assert!(!is_open(&desk, cx));
    is_saved(&desk, cx);
    // Each step was kept before the next one, and the file is made of the last.
    let did = did(&desk);
    let last = did.iter().rposition(|it| it.starts_with("keep"));
    assert!(last < did.iter().position(|it| it == "save"), "{did:?}");
    // Nothing of it went to the AI, and nobody took anything for a command to another app.
    assert!(desk.engine.submitted.borrow().is_empty());
    assert!(desk.engine.videos.borrow().is_empty());
    assert!(desk.engine.pressed.borrow().is_empty());
}

const ENGLISH: [&str; 7] = [
    "open it",
    "go to 5 seconds",
    "cut off everything before here",
    "cut out from 0:12 to 0:18",
    "hide the mail address",
    "save it",
    "close it",
];

#[gpui::test]
fn a_video_is_cut_by_voice(cx: &mut TestAppContext) {
    is_cut(Desk::hears, ENGLISH, cx);
}

/// The microphone is on, and nobody touches a key.
#[gpui::test]
fn a_video_is_cut_without_a_key(cx: &mut TestAppContext) {
    is_cut(Desk::hears_by_itself, ENGLISH, cx);
}

#[gpui::test]
fn a_video_is_cut_by_typing(cx: &mut TestAppContext) {
    is_cut(Desk::says, ENGLISH, cx);
}

#[gpui::test]
fn a_video_is_cut_in_hindi(cx: &mut TestAppContext) {
    let words = [
        "open it",
        "0:05 पर जाओ",
        "0:05 से पहले सब हटाओ",
        "0:12 से 0:18 तक काट दो",
        "email छुपाओ",
        "सेव करो",
        "close it",
    ];
    is_cut(Desk::hears, words, cx);
}

/// Only "Open it" is a click here. The cut is the order that the timeline gives, and no mouse: its clicks are tested with the window.
#[gpui::test]
fn nobody_needs_to_speak(cx: &mut TestAppContext) {
    let desk = recorded(cx);
    assert!(press(&desk, Action::Choose(1), cx), "Open it");
    assert!(is_open(&desk, cx));
    did(&desk);
    let times = [12_000, 18_000].map(|at| At(Millis(at)));
    let cut = Order::CutOut(Stretch::Between(times[0], times[1]));
    let is_cut = desk.studio.update(cx, |studio, cx| {
        studio.in_film_window(cx, |film, window, cx| {
            film.hear(&[cut], Millis(0), By::Person, window, cx).is_ok()
        })
    });
    cx.run_until_parked();
    assert_eq!(is_cut, Some(true));
    assert_eq!(did(&desk), ["keep 1 cuts"]);
    desk.studio.update(cx, |studio, cx| {
        studio.in_film_window(cx, |_, window, _| window.remove_window());
    });
    cx.run_until_parked();
    assert!(!is_open(&desk, cx));
    assert_eq!(desk.films.played.lock().closed, 2);
    assert!(desk.engine.submitted.borrow().is_empty());
}
