//! What is said and pressed after the end of a recording.

use super::*;
use crate::voice::{NotDone, Open};
use openctrl_core::film::Format;

/// It ended by itself, and the person still explains something.
fn ends_by_itself(desk: &Desk, cx: &mut TestAppContext) -> Arc<FakeFilm> {
    let film = records(desk, usual(), cx);
    film.set_unnoticed(Some(Instant::now()));
    is_over(&film, kept(), cx);
    film
}

/// The offer stays, because they have not seen it yet.
#[gpui::test]
fn whoever_goes_on_explaining_reads_that_it_is_over(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    ends_by_itself(&desk, cx);
    let bar = desk.bar(cx);
    let hint =
        |cx: &mut TestAppContext| bar.read_with(cx, |bar, _| bar.trouble_in_words()).unwrap();
    desk.hear(Moment::Open(Open::default()), cx);
    assert_eq!(hint(cx), None);
    desk.hear(Moment::Aside(Aside::NotDone(NotDone::RecordingIsOver)), cx);
    desk.hear(Moment::Open(Open::default()), cx);
    assert!(hint(cx).unwrap().contains("recording is over"));
    assert!(matches!(desk.shown(cx), Some(Scene::Offer { .. })));
    assert!(desk.engine.submitted.borrow().is_empty());
    desk.hears("copy it", cx);
    desk.hear(Moment::Open(Open::default()), cx);
    assert_eq!(hint(cx), None, "what they say now is done");
    assert_eq!(*desk.films.did.lock().unwrap(), ["begin", "copy"]);
}

/// The bar was closed, and opens for its name. What they said with it was not done.
#[gpui::test]
fn whoever_calls_beside_music_reads_why_nothing_comes(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    records(&desk, usual(), cx);
    desk.hear(Moment::Called(Instant::now()), cx);
    desk.hear(Moment::Aside(Aside::NotDone(NotDone::BesideSound)), cx);
    let music = Open {
        plays: true,
        ..Open::default()
    };
    desk.hear(Moment::Open(music), cx);
    let bar = desk.bar(cx);
    let says = bar.read_with(cx, |bar, _| bar.trouble_in_words()).unwrap();
    let says = says.unwrap();
    assert!(
        says.starts_with("Something plays, so I did not do that."),
        "{says}"
    );
    assert!(
        !says.contains("the keys"),
        "what they are called on this computer: {says}"
    );
}

/// Nobody means anything else with it at this moment, and an AI would look for something to delete.
#[gpui::test]
fn what_is_offered_can_be_thrown_away(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    ends_by_itself(&desk, cx);
    desk.hear(Moment::Aside(Aside::Recording(During::ThrowAway)), cx);
    let deleted = "delete 1".to_string();
    let did = || std::mem::take(&mut *desk.pictures.did.lock().unwrap());
    assert!(did().contains(&deleted));
    desk.hears("undo that", cx);
    assert!(did().contains(&"bring back".into()));
    // Once something else was said, the same words are about that.
    desk.hears("throw it away", cx);
    assert_eq!(desk.engine.submitted.take(), ["throw it away"]);
    assert!(!did().contains(&deleted));
}

#[gpui::test]
fn whoever_presses_a_button_of_the_offer_knows(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = ends_by_itself(&desk, cx);
    desk.studio.update(cx, |studio, cx| {
        studio.press(openctrl_core::Action::Choose(0), cx)
    });
    assert!(film.unnoticed().is_none());
}

/// There is no button for that, but it is what most people say next.
#[gpui::test]
fn what_is_offered_can_be_saved(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    ends_by_itself(&desk, cx);
    desk.hears("save it as a gif", cx);
    assert!(desk.engine.submitted.borrow().is_empty());
    let saved = desk.films.saved.lock().unwrap().clone();
    let [(of, how)] = &saved[..] else {
        panic!("{saved:?}");
    };
    assert!(*of == id() && how.format == Format::Gif);
}
