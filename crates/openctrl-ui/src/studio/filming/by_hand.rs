//! Somebody drags the real sign with a real mouse. Nobody else can show that it goes along, and that the app in front keeps the
//! keyboard:
//!
//!     cargo test -p openctrl-ui by_hand -- --ignored --nocapture
//!
//! Nothing is recorded, and nothing is pressed by itself.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]

use super::seen::Sees;
use super::sign::{SMALLEST, Sign};
use crate::home::tests::{FakeHome, preferences};
use crate::note::hidden_window;
use crate::panel::{self, Panel};
use crate::place;
use crate::studio::Films;
use crate::studio::tests::films::{FakeFilm, FakeFilms, usual};
use gpui::{AppContext, AsyncApp, Bounds, WindowHandle, point, px};
use openctrl_core::film::During;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(120);
const LOOK_AGAIN: Duration = Duration::from_millis(50);

#[derive(Debug, Default, PartialEq)]
struct Came {
    was_dragged: bool,
    was_stopped: bool,
    took_the_keyboard: bool,
}

#[test]
#[ignore = "somebody has to drag the sign and press Stop on it"]
fn the_sign_goes_along_with_the_mouse_and_takes_no_keyboard() {
    let came = Arc::new(Mutex::new(Came::default()));
    let tells = came.clone();
    gpui_platform::application().run(move |cx| {
        let films = FakeFilms::default();
        let begun = films.begun();
        let film = films.records(usual());
        let home = preferences(Rc::new(FakeHome::default()), cx);
        let seen = Sees::default().look(&film.state.lock().unwrap(), Instant::now());
        let sign = Sign::new(film.clone(), home, seen);
        let opened = cx.open_window(hidden_window(), |_, cx| cx.new(|_| sign));
        cx.spawn(async move |cx| {
            let window = opened.await.unwrap();
            *tells.lock().unwrap() = watches(window, &film, cx).await;
            drop((films, begun));
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    let came = came.lock().unwrap();
    println!("{came:?}");
    let expected = Came {
        was_dragged: true,
        was_stopped: true,
        took_the_keyboard: false,
    };
    assert_eq!(*came, expected);
}

async fn watches(window: WindowHandle<Sign>, film: &FakeFilm, cx: &mut AsyncApp) -> Came {
    let panel = window.update(cx, |_, window, _| Panel::of(window));
    let panel = panel.unwrap().unwrap();
    let scale = panel::displays()[0].scale;
    let at = Bounds::new(
        point(px(200.0), px(200.0)),
        SMALLEST.map(|side| side * scale),
    );
    let front = panel::front().map(|it| it.window);
    panel.prepare();
    panel.show(at, false);
    println!("Drag the sign to another place, also to another display. Then press Stop on it.");
    let mut came = Came::default();
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end && !came.was_stopped {
        let corner = panel.corner().unwrap();
        came.was_dragged |= place::is_elsewhere(corner, at.origin);
        came.took_the_keyboard |= panel::front().map(|it| it.window) != front;
        came.was_stopped = film.told.lock().unwrap().contains(&During::Stop);
        cx.background_executor().timer(LOOK_AGAIN).await;
    }
    came
}
