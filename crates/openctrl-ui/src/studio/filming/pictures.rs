//! Draws every state of the sign, and the line at the end, into pictures, to compare them with the design:
//!
//!     cargo test -p openctrl-ui studio::filming::pictures -- --ignored
//!
//! They land beside those of the bar.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]

use super::seen::{Seen, Sees};
use super::sign::{SMALLEST, Sign};
use super::{COPY, OPEN};
use crate::home::tests::{FakeHome, preferences};
use crate::pictures::save;
use crate::scene_view::SceneView;
use crate::studio::Films;
use crate::studio::tests::films::{FakeFilms, usual};
use crate::theme::Theme;
use gpui::{
    AppContext, Context, Entity, HeadlessAppContext, IntoElement, ParentElement, Render, Styled,
    Window, div, px, rgb, size,
};
use gpui_platform_apple::AppleTextSystem;
use openctrl_core::Scene;
use openctrl_core::film::{End, Kind, Millis, Note, Phase, Source, State, With};
use openctrl_core::settings::{Appearance, Settings};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

struct Board([(bool, Vec<Entity<Sign>>); 2]);

impl Render for Board {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .children(self.0.iter().map(|(dark, signs)| {
                let theme = Theme::new(*dark, None);
                let line = |text: String| Scene::Offer {
                    text,
                    buttons: [COPY, OPEN].map(str::to_owned).into(),
                };
                let ends = [
                    line("Video kept, 0:48".into()),
                    line(format!("Video kept, 1:00:00. {}", End::TimeUp.in_words())),
                ];
                let ends = ends
                    .map(|scene| SceneView::new(&scene, &theme, |_, _, _| {}).has_keyboard(true));
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(px(20.0))
                    .p(px(32.0))
                    .bg(rgb(if *dark { 0x2a2d2f } else { 0xe4e6e8 }))
                    .children(signs.iter().map(|sign| {
                        // As large as its window would be.
                        div().h(px(96.0)).w(SMALLEST.width).child(sign.clone())
                    }))
                    .children(ends)
            }))
    }
}

/// The design has four of them. The others are what else can happen.
fn states() -> Vec<State> {
    let with = With {
        my_voice: true,
        camera: true,
        ..With::default()
    };
    let state = |phase, kind, with, seconds| State {
        phase,
        length: Millis::of_seconds(seconds),
        ..State::new(kind, with, 3)
    };
    let all = With {
        my_voice: true,
        computer: true,
        camera: true,
        pointer: true,
    };
    let mut noted = state(Phase::Records, Kind::Area, with, 75);
    noted.notes.push(Note {
        about: Source::Camera,
        words: "The camera is gone. The recording goes on without it, and takes it again as soon as it is there".into(),
    });
    let only_sound = With {
        camera: false,
        ..all
    };
    vec![
        state(Phase::GetsReady(3), Kind::Window, with, 0),
        state(Phase::Records, Kind::Window, with, 42),
        state(Phase::Paused, Kind::Window, with, 42),
        state(Phase::Ends, Kind::Window, with, 48),
        state(Phase::Records, Kind::Window, all, 754),
        state(Phase::Records, Kind::Sound, only_sound, 42),
        noted,
        state(Phase::Records, Kind::Screen, with, 51 * 60),
        state(Phase::GetsReady(300), Kind::Screen, all, 0),
    ]
}

/// As if somebody had spoken until then, as loud as in the design.
fn seen(state: &State) -> Seen {
    let mut sees = Sees::default();
    let now = Instant::now();
    if state.phase == Phase::Records {
        for height in [5.0_f32, 9.0, 14.0, 8.0, 16.0, 11.0, 6.0, 13.0, 9.0] {
            let voice = (height - 2.0) / 14.0;
            let before = State {
                voice,
                ..state.clone()
            };
            sees.look(&before, now);
        }
    }
    let now_heard = State {
        voice: 3.0 / 14.0,
        ..state.clone()
    };
    sees.look(&now_heard, now)
}

#[test]
#[ignore = "draws pictures to look at"]
fn sign() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let films = FakeFilms::default();
    let _begun = films.begun();
    let film = films.records(usual());
    let window = cx.open_window(size(px(1280.0), px(1340.0)), |_, cx| {
        let sides = [(false, Appearance::Light), (true, Appearance::Dark)];
        let sides = sides.map(|(dark, appearance)| {
            let first = Settings {
                appearance,
                ..Settings::default()
            };
            let home = preferences(
                Rc::new(FakeHome {
                    first,
                    ..FakeHome::default()
                }),
                cx,
            );
            let signs = states().into_iter().map(|state| {
                let sign = Sign::new(film.clone(), home.clone(), seen(&state));
                cx.new(|_| sign)
            });
            (dark, signs.collect())
        });
        cx.new(|_| Board(sides))
    });
    cx.run_until_parked();
    save(&mut cx, window.unwrap().into(), "film-sign.png");
}
