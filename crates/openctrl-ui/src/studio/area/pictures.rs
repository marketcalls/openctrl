//! Draws the dark window with an area and the bar for taking into pictures, to compare them with the design:
//!
//!     cargo test -p openctrl-ui studio::area::pictures -- --ignored
//!
//! They land beside those of the bar.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]

use super::tests::shown;
use super::*;
use crate::home::tests::{FakeHome, preferences};
use crate::pictures::save;
use crate::studio::tests::films::there;
use gpui::{
    Bounds, HeadlessAppContext, IntoElement, ParentElement, Render, Styled, Window, div, px, rgb,
    size,
};
use gpui_platform_apple::AppleTextSystem;
use openctrl_core::preset::{self, Way};
use openctrl_core::settings::{Appearance, Settings};
use openctrl_core::taking::choose::{Order, read};
use openctrl_core::taking::{self, ShownWindow, What};
use std::rc::Rc;
use std::sync::Arc;

/// Of the design.
const SCREEN: (f32, f32) = (1600.0, 1060.0);

/// Something that lies below.
struct Ground(Entity<AreaWindow>);

impl Render for Ground {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let at = |[x, y, width, height]: [f32; 4], color: u32| {
            let at = div().absolute().left(px(x)).top(px(y)).bg(rgb(color));
            at.w(px(width)).h(px(height))
        };
        div()
            .size_full()
            .relative()
            .bg(rgb(0xb4bac0))
            .child(at([410.0, 96.0, 780.0, 562.0], 0xfbfaf6).rounded(px(8.0)))
            .child(at([410.0, 182.0, 780.0, 250.0], 0x8aa1a8))
            .child(at([766.0, 473.0, 192.0, 34.0], 0xffffff).border_1())
            .child(at([1042.0, 540.0, 120.0, 34.0], 0x1f5c5a).rounded(px(4.0)))
            .child(div().absolute().size_full().child(self.0.clone()))
    }
}

fn windows() -> Vec<ShownWindow> {
    vec![
        shown(1, "Browser", [410.0, 96.0, 780.0, 562.0]),
        shown(2, "Notes", [80.0, 300.0, 700.0, 500.0]),
    ]
}

/// A window of this size, in which these sentences were heard.
fn draws(name: &str, dark: bool, (width, height): (f32, f32), sentences: &[&str]) {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let look = match dark {
        true => Appearance::Dark,
        false => Appearance::Light,
    };
    let home = Rc::new(FakeHome {
        first: Settings {
            appearance: look,
            ..Settings::default()
        },
        ..FakeHome::default()
    });
    let all = Bounds::new(Point::default(), size(px(width), px(height)));
    let displays = [Display {
        area: all,
        all,
        scale: 1.0,
    }];
    let seen = taking::Shown {
        displays: vec![taking::Display {
            place: openctrl_core::screen::Place {
                width,
                height,
                ..Default::default()
            },
            scale: 1.0,
        }],
        windows: windows(),
        around: Vec::new(),
    };
    let window = cx
        .open_window(all.size, |window, cx| {
            let home = preferences(home, cx);
            home.update(cx, |home, cx| {
                let way = Way::default();
                let lesson = Way {
                    what: preset::What::VideoOfWindow,
                    my_voice: true,
                    computer_sound: true,
                    pointer: true,
                    ..Way::default()
                };
                let note = Way {
                    what: preset::What::OnlySound,
                    my_voice: true,
                    ..Way::default()
                };
                let keep = |settings: &mut Settings| {
                    settings.presets.keep("report picture", way).unwrap();
                    settings.presets.keep("lesson video", lesson).unwrap();
                    settings.presets.keep("voice note", note).unwrap();
                };
                home.change(keep, cx);
            });
            let take = Wanted::Picture(Take::of(What::AreaByHand));
            let chooser = Chooser::new(&displays, all.center(), &seen, &take, home).unwrap();
            let chooser = cx.new(|_| chooser);
            let area = cx.new(|cx| AreaWindow::new(chooser.clone(), 0, window, cx));
            for sentence in sentences {
                let orders = match *sentence {
                    // The form in the design.
                    "form" => {
                        chooser.update(cx, |it, cx| {
                            it.press((748.0, 440.0), 1, cx);
                            it.drag((1178.0, 588.0), true, cx);
                            it.release((1178.0, 588.0), cx);
                        });
                        continue;
                    }
                    "preset" | "preset for videos" | "preset for only sound" => {
                        let preferences = chooser.read(cx).preferences.read(cx);
                        let place = match *sentence {
                            "preset" => 0,
                            "preset for videos" => 1,
                            _ => 2,
                        };
                        let preset = &preferences.settings().presets.all()[place];
                        vec![Order::Preset(preset.clone())]
                    }
                    // As the system answers on a computer without one.
                    "no camera is there" => {
                        chooser.update(cx, |it, _| {
                            it.devices.looked(Some(there()), it.choice.with())
                        });
                        continue;
                    }
                    sentence => read(sentence).unwrap(),
                };
                chooser.update(cx, |it, cx| it.follow(&orders, cx));
            }
            cx.new(|_| Ground(area))
        })
        .unwrap();
    cx.run_until_parked();
    save(&mut cx, window.into(), name);
}

#[test]
#[ignore = "draws pictures to look at"]
fn area() {
    for dark in [false, true] {
        let name = |what: &str| {
            let look = if dark { "dark" } else { "light" };
            format!("area-{what}-{look}.png")
        };
        draws(&name("form"), dark, SCREEN, &["preset", "form"]);
        draws(&name("nothing"), dark, SCREEN, &[]);
        let all = ["the whole screen", "with the pointer", "in 7 seconds"];
        draws(&name("whole"), dark, SCREEN, &all);
        draws(&name("window"), dark, (1280.0, 720.0), &["window one"]);
        draws(&name("small"), dark, (800.0, 600.0), &["top left corner"]);
        let video = ["preset for videos", "window one"];
        draws(&name("video"), dark, SCREEN, &video);
        let without = ["a video", "no camera is there", "form"];
        draws(&name("video-without-camera"), dark, SCREEN, &without);
        draws(&name("video-small"), dark, (683.0, 384.0), &video);
        let sound = ["a video", "only my voice and the sound of the computer"];
        draws(&name("sound"), dark, SCREEN, &sound);
        draws(&name("sound-window"), dark, (910.0, 512.0), &sound);
        let note = ["preset for only sound"];
        draws(&name("sound-small"), dark, (683.0, 384.0), &note);
    }
}
