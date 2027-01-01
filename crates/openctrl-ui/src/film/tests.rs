//! The window for cutting, with an app that writes down what it was asked for, and a video that is only numbers.

mod fake;

use super::*;
use crate::home::tests::preferences;
pub use fake::{FakeHost, Played, Plays, to_cut};
use gpui::{TestAppContext, px, size};
use openctrl_core::editor::{Area, At};
use openctrl_core::film::{Moment, Said, Stretch, understand};
use openctrl_picture::{Thing, ThingKind};

struct Desk {
    host: Rc<FakeHost>,
    played: Played,
    window: WindowHandle<FilmWindow>,
}

impl Desk {
    fn new(cx: &mut TestAppContext) -> Desk {
        let (host, played) = (Rc::new(FakeHost::default()), Played::default());
        let (film, for_it) = (to_cut("Our cabin", &played), host.clone());
        let home = cx.update(|cx| preferences(Rc::default(), cx));
        let window = cx.open_window(size(px(1440.0), px(900.0)), |window, cx| {
            FilmWindow::new(film, for_it, home, window, cx)
        });
        cx.run_until_parked();
        Desk {
            host,
            played,
            window,
        }
    }

    /// As the part of the studio does it that hears the sentences.
    fn says(&self, words: &str, cx: &mut TestAppContext) -> Result<Vec<Done>, NotDone> {
        let done = self.window.update(cx, |film, window, cx| {
            let seen = film.seen();
            let Said::Orders(orders) = understand(words, &seen) else {
                panic!("nobody understands {words}");
            };
            film.hear(&orders, seen.here, By::Person, window, cx)
        });
        cx.run_until_parked();
        done.unwrap()
    }
}

#[gpui::test]
fn what_was_cut_is_kept_and_played_without_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("cut from 12 to 18 seconds", cx).unwrap();
    let kept = desk.host.kept.borrow();
    assert_eq!(kept.len(), 1, "once for one sentence");
    assert_eq!(kept[0].0.cuts.len(), 1);
    assert_eq!(kept[0].1.before.len(), 1, "one step can be taken back");
    assert_eq!(desk.played.lock().changes.as_ref(), Some(&kept[0].0));
}

/// The sentence takes its time, and the video stood still meanwhile.
#[gpui::test]
fn here_is_where_the_word_began(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let orders = [Order::GoTo(Moment::At(Millis(20_000))), Order::Play];
    let here = |cx: &mut TestAppContext| desk.window.update(cx, |it, _, _| it.seen().here).unwrap();
    let noticed = Instant::now();
    desk.window
        .update(cx, |film, window, cx| {
            film.hear(&orders, Millis(0), By::Person, window, cx)
                .unwrap();
            film.speaks_since(noticed, cx);
        })
        .unwrap();
    assert!(!desk.played.lock().plays, "it makes no sound");
    let at_first = here(cx);
    assert!(at_first <= Millis(20_000), "{at_first:?}");
    desk.window
        .update(cx, |film, _, cx| {
            film.speaks_since(noticed + Duration::from_secs(1), cx); // later in the same sentence
            assert_eq!(film.seen().here, at_first);
            film.speaks_since(noticed - Duration::from_secs(2), cx); // the ears know it better
            assert_eq!(film.seen().here, Millis(at_first.0 - 2_000));
            film.speaks_no_more(cx);
        })
        .unwrap();
    // Whoever says "stop" and then "cut off everything before here" means the same place.
    assert!(!desk.played.lock().plays, "it plays on when they say so");
    assert_eq!(here(cx), Millis(at_first.0 - 2_000));
    desk.window
        .update(cx, |film, _, cx| {
            film.speaks_since(Instant::now(), cx);
            film.speaks_no_more(cx);
        })
        .unwrap();
    assert_eq!(here(cx), Millis(at_first.0 - 2_000), "it stood still");
}

/// "Hide the address" needs the words of the picture that they mean, also if that is not the one they see.
#[gpui::test]
fn another_picture_can_be_read_before(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let price = Thing {
        name: "Price".into(),
        kind: ThingKind::Word { first: true },
        area: Area {
            x: 300.0,
            y: 200.0,
            width: 60.0,
            height: 20.0,
        },
    };
    let orders = [
        Order::GoTo(Moment::At(Millis(20_000))),
        Order::Hide(At::Named("price".into()), Stretch::Everything),
    ];
    let hides = |film: &mut FilmWindow, window: &mut Window, cx: &mut Context<FilmWindow>| {
        film.hear(&orders, Millis(0), By::Person, window, cx)
            .is_ok()
    };
    desk.window
        .update(cx, |film, window, cx| {
            assert!(!hides(film, window, cx), "nobody has read it");
            assert_eq!(film.has_to_read(&orders, Millis(0)), [Millis(20_000)]);
            film.sees_at(Millis(20_000), vec![price]);
            assert!(hides(film, window, cx));
            assert_eq!(film.changes().hidden.len(), 1);
        })
        .unwrap();
}

#[gpui::test]
fn its_files_go_back_to_the_app(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("close it", cx).unwrap();
    assert!(desk.window.update(cx, |_, _, _| ()).is_err());
    assert_eq!(desk.host.closed.get(), 1);
    assert_eq!(desk.played.lock().closed, 2, "the player and the strip");
}
