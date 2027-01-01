//! The words for a recording, and what comes at its end.

use super::*;
use crate::studio::tests::Desk;
use crate::studio::tests::films::{FakeFilm, usual};
use crate::studio::{Deletion, Made};
use gpui::TestAppContext;
use openctrl_core::Scene;
use openctrl_core::film::{End, Millis, Record};

fn records(desk: &Desk, record: Record, cx: &mut TestAppContext) -> Arc<FakeFilm> {
    let film = desk.films.records(record);
    cx.run_until_parked();
    film
}

fn is_over(film: &FakeFilm, became: Became, cx: &mut TestAppContext) {
    *film.became.lock().unwrap() = Some(became);
    cx.executor().advance_clock(LOOK_AGAIN);
    cx.run_until_parked();
}

/// 48 seconds of it.
fn kept() -> Became {
    Became::Kept {
        id: id(),
        length: Millis(48_000),
        end: End::Stopped,
    }
}

fn id() -> Id {
    Id::read("20270101-104200").unwrap()
}

#[gpui::test]
fn the_few_words_for_a_recording_come_to_it_and_nothing_else(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.hears("stop recording", cx);
    assert_eq!(desk.engine.submitted.take(), ["stop recording"]);
    let film = records(&desk, usual(), cx);
    for words in ["wait", "go on", "remember this place", "stop recording"] {
        desk.hears(words, cx);
    }
    let told = std::mem::take(&mut *film.told.lock().unwrap());
    use During::{GoOn, Mark, Pause, Stop};
    assert_eq!(told, [Pause, GoOn, Mark, Stop]);
    assert!(desk.engine.submitted.borrow().is_empty());
    desk.hears("open the calculator", cx);
    assert_eq!(desk.engine.submitted.take(), ["open the calculator"]);
}

/// A task runs as well. A short word is for that, as always, and the recording goes on.
#[gpui::test]
fn beside_a_task_only_plain_words_are_for_the_recording(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    desk.hears("stop", cx);
    assert!(film.told.lock().unwrap().is_empty());
    assert_eq!(desk.engine.added.take(), ["stop"]);
    desk.hears("stop recording", cx);
    assert_eq!(*film.told.lock().unwrap(), [During::Stop]);
}

#[gpui::test]
fn what_was_recorded_is_offered_and_opens_only_if_somebody_says_so(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    assert!(desk.can_stop(cx), "stop means something");
    is_over(&film, kept(), cx);
    let offer = Scene::Offer {
        text: "Video kept, 0:48".into(),
        buttons: vec!["Copy".into(), "Open it".into()],
    };
    assert_eq!(desk.shown(cx), Some(offer));
    assert_eq!(*desk.films.did.lock().unwrap(), ["begin"]);
    assert!(!desk.can_stop(cx));
    desk.hears("open it", cx);
    let did = desk.films.did.lock().unwrap().clone();
    assert_eq!(did[1..], [format!("open {}", id())]);
}

#[gpui::test]
fn the_button_copies_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    is_over(&film, kept(), cx);
    desk.hears("copy", cx);
    assert_eq!(*desk.films.did.lock().unwrap(), ["begin", "copy"]);
    assert!(desk.engine.pressed.borrow().is_empty());
    assert!(desk.can_stop(cx), "it is still being made");
    let saving = desk.films.saving.lock().unwrap().clone().unwrap();
    *saving.0.lock().unwrap() = Some(Made::Done(Ok("Copied".into())));
    cx.executor().advance_clock(LOOK_AGAIN);
    cx.run_until_parked();
    assert!(matches!(desk.shown(cx), Some(Scene::Done { text, .. }) if text == "Copied"));
    assert!(!desk.can_stop(cx));
}

#[gpui::test]
fn what_was_thrown_away_comes_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.hears("throw it away", cx);
    assert_eq!(*film.told.lock().unwrap(), [During::ThrowAway]);
    let deletion = Deletion {
        number: 0,
        told: "The video is in the trash".into(),
    };
    is_over(&film, Became::ThrownAway(deletion), cx);
    let undo =
        |scene| matches!(scene, Some(Scene::Done { undo: Some(undo), .. }) if undo == "Undo");
    assert!(undo(desk.shown(cx)));
    desk.hears("undo that", cx);
    assert!(
        desk.pictures
            .did
            .lock()
            .unwrap()
            .contains(&"bring back".into())
    );
}
