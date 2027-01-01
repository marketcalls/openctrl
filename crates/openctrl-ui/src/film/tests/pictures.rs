//! The window for cutting as the design shows it, in light and in dark, the settings of every tool, and a video of an hour:
//!
//! `cargo test -p openctrl-ui --lib film::tests::pictures -- --ignored`

use super::fake::{FakeHost, Played, cut_before, recorded};
use super::*;
use crate::photo::tests::pictures::{last_pictures, page, screens};
use crate::photo::tests::preferences;
use crate::pictures::save;
use crate::window_bar::{HEIGHT, LEAST_HEIGHT, LEAST_WIDTH, WIDTH};
use gpui::HeadlessAppContext;
use image::{RgbaImage, imageops::crop_imm};
use openctrl_core::editor::{Amount, Area, At};
use openctrl_core::film::{List, Stretch, Track};
use openctrl_core::settings::Appearance;

/// 780 x 478 points of the page, with blue in the place of red.
fn ground(cx: &mut HeadlessAppContext) -> Arc<RgbaImage> {
    let page = page(cx);
    let page = RgbaImage::from_raw(page.width(), page.height(), page.data().to_vec()).unwrap();
    let mut ground = crop_imm(&page, 0, 0, 1560, 956).to_image();
    for pixel in ground.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(ground)
}

/// Somebody speaks, and waits from time to time.
fn loudness(length: u64, each: u64) -> StripNow {
    let voice = (0..length / each).map(|at| {
        let seconds = (at * each) as f32 / 1_000.0;
        let words = (seconds * 7.9).sin().abs() * (0.45 + 0.55 * (seconds * 1.3).sin().abs());
        let waits = (seconds / 6.0) as u32 % 5 == 4;
        (if waits { 0.05 } else { words } * 255.0) as u8
    });
    let computer = (0..length / each).map(|at| ((at * 37) % 90) as u8);
    StripNow {
        loudness: vec![voice.collect(), computer.collect()],
        each: Millis(each),
        is_complete: true,
    }
}

struct Shown {
    size: (f32, f32),
    dark: bool,
    recorded: Recorded,
}

fn window(
    cx: &mut HeadlessAppContext,
    shown: Shown,
    ground: &Arc<RgbaImage>,
    last: &[host::LastPicture],
) -> WindowHandle<FilmWindow> {
    let played = Played::default();
    let length = shown.recorded.length.0;
    {
        let mut plays = played.lock();
        plays.ground = Some(ground.clone());
        plays.small = (length / 1_000).clamp(1, 240) as usize;
        plays.strip = Arc::new(loudness(length, 20));
    }
    let changes = Changes::first(&shown.recorded);
    let film = cut_before("How to book", shown.recorded, changes, &played);
    let host = FakeHost::default();
    *host.last.borrow_mut() = last.to_vec();
    let look = match shown.dark {
        true => Appearance::Dark,
        false => Appearance::Light,
    };
    let preferences = cx.update(|cx| preferences(look, cx));
    let (width, height) = shown.size;
    let window = cx.open_window(size(px(width), px(height)), move |window, cx| {
        cx.new(|cx| FilmWindow::new(film, Rc::new(host), preferences, window, cx))
    });
    cx.run_until_parked();
    window.unwrap()
}

fn give(cx: &mut HeadlessAppContext, window: WindowHandle<FilmWindow>, orders: &[Order]) {
    window
        .update(cx, |film, window, cx| film.give(orders, window, cx))
        .unwrap();
    cx.run_until_parked();
}

fn take(cx: &mut HeadlessAppContext, window: WindowHandle<FilmWindow>, tool: Tool) {
    window
        .update(cx, |film, window, cx| film.take(tool, window, cx))
        .unwrap();
    cx.run_until_parked();
}

fn at(seconds: u64) -> Moment {
    Moment::At(Millis(seconds * 1_000))
}

/// The state that the design shows.
fn as_in_the_design() -> Vec<Order> {
    vec![
        Order::Loudness(Some(Track::Computer), Amount::To(40.0)),
        Order::CutOut(Stretch::Between(at(12), at(18))),
        Order::Choose(at(12), at(18)),
        Order::GoTo(at(21)),
    ]
}

fn usual(dark: bool) -> Shown {
    Shown {
        size: (WIDTH, HEIGHT),
        dark,
        recorded: recorded(),
    }
}

fn last(cx: &mut HeadlessAppContext) -> Vec<host::LastPicture> {
    let mut last = last_pictures(cx, false);
    last.swap(0, 2);
    for (place, it) in last.iter_mut().enumerate() {
        it.open = place == 0;
    }
    last
}

#[test]
#[ignore = "draws pictures to look at"]
fn film() {
    let mut cx = screens();
    let (ground, last) = (ground(&mut cx), last(&mut cx));
    for dark in [false, true] {
        let name = if dark { "dark" } else { "light" };
        let one = window(&mut cx, usual(dark), &ground, &last);
        give(&mut cx, one, &as_in_the_design());
        save(&mut cx, one.into(), &format!("film-{name}.png"));
        let least = Shown {
            size: (LEAST_WIDTH, LEAST_HEIGHT),
            ..usual(dark)
        };
        let least = window(&mut cx, least, &ground, &last);
        give(&mut cx, least, &as_in_the_design());
        save(&mut cx, least.into(), &format!("film-small-{name}.png"));
    }
    let large = Shown {
        size: (2_200.0, 1_300.0),
        ..usual(false)
    };
    let large = window(&mut cx, large, &ground, &last);
    give(&mut cx, large, &as_in_the_design());
    save(&mut cx, large.into(), "film-large.png");
}

#[test]
#[ignore = "draws pictures to look at"]
fn film_settings() {
    let mut cx = screens();
    let (ground, last) = (ground(&mut cx), last(&mut cx));
    let hidden = |x, y, width, height| {
        At::Area(Area {
            x,
            y,
            width,
            height,
        })
    };
    for (tool, dark) in Tool::all().zip([false, true].into_iter().cycle()) {
        let recorded = Recorded {
            marks: List::from(vec![Millis(8_000), Millis(26_500)]),
            own_commands: List::from(vec![Part::between(Millis(38_000), Millis(41_400))]),
            ..recorded()
        };
        let shown = Shown {
            recorded,
            ..usual(dark)
        };
        let one = window(&mut cx, shown, &ground, &last);
        give(&mut cx, one, &as_in_the_design());
        let orders = [
            Order::TrimStart(at(3)),
            Order::TrimEnd(at(45)),
            Order::Hide(
                hidden(710.0, 804.0, 540.0, 70.0),
                Stretch::Between(at(5), at(30)),
            ),
            Order::Hide(
                hidden(50.0, 830.0, 200.0, 70.0),
                Stretch::Between(at(20), at(34)),
            ),
        ];
        give(&mut cx, one, &orders);
        take(&mut cx, one, tool);
        one.update(&mut cx, |film, window, cx| {
            let id = film.cutter.changes().hidden[1].id;
            film.press(rows::Press::Hidden(id), window, cx);
        })
        .unwrap();
        let name = tool.name().to_lowercase().replace(' ', "-");
        save(&mut cx, one.into(), &format!("film-tool-{name}.png"));
    }
}

/// An hour with many cuts, all of it and a part. And what cannot be changed, and what is only sound.
#[test]
#[ignore = "draws pictures to look at"]
fn film_others() {
    let mut cx = screens();
    let (ground, last) = (ground(&mut cx), last(&mut cx));
    let hour = Shown {
        recorded: Recorded {
            length: Millis(3_600_000),
            marks: List::from((1..9).map(|it| Millis(it * 380_000)).collect::<Vec<_>>()),
            ..recorded()
        },
        ..usual(false)
    };
    let hour = window(&mut cx, hour, &ground, &last);
    let cuts = (0..300).map(|it| {
        let from = Millis(it * 12_000 + 1_000);
        let to = Millis(from.0 + 2_500 + it * 7);
        Order::CutOut(Stretch::Between(Moment::At(from), Moment::At(to)))
    });
    give(&mut cx, hour, &cuts.collect::<Vec<_>>());
    give(&mut cx, hour, &[Order::GoTo(at(1_805))]);
    save(&mut cx, hour.into(), "film-hour.png");
    let closer = |film: &mut FilmWindow, window: &mut Window, cx: &mut Context<FilmWindow>| {
        let scope = film.scope(&film.tracks(window));
        film.timeline.close = scope.closer(60.0, scope.x(film.here()));
        cx.notify();
    };
    hour.update(&mut cx, closer).unwrap();
    cx.run_until_parked();
    save(&mut cx, hour.into(), "film-hour-closer.png");

    let mut newer = recorded();
    newer.unknown.insert("speed".into(), 2.into());
    let newer = Shown {
        recorded: newer,
        ..usual(true)
    };
    let newer = window(&mut cx, newer, &ground, &last);
    save(&mut cx, newer.into(), "film-newer.png");

    let sound = Shown {
        recorded: Recorded {
            kind: openctrl_core::film::Kind::Sound,
            tracks: openctrl_core::film::Tracks {
                voice: true,
                ..Default::default()
            },
            ..recorded()
        },
        ..usual(true)
    };
    let sound = window(&mut cx, sound, &ground, &last);
    save(&mut cx, sound.into(), "film-sound.png");
}
