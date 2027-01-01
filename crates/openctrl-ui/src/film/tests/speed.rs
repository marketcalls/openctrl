//! How long the window takes for a video of an hour with 300 cuts, and for one that plays:
//!
//! `cargo test -p openctrl-ui --lib film::tests::speed -- --ignored --nocapture`
//!
//! The window is not optimized in a test, so it is faster in the app.

use super::*;
use gpui::{MouseMoveEvent, ScrollDelta, ScrollEvent};
use openctrl_core::film::List;

/// As long as a video may be, with everything that can stand in its timeline.
fn an_hour(cx: &mut TestAppContext) -> Desk {
    let length = 3_600_000;
    let recorded = Recorded {
        length: Millis(length),
        marks: List::from((1..60).map(|it| Millis(it * 60_000)).collect::<Vec<_>>()),
        ..recorded()
    };
    let change = |it: &mut Changes| {
        for at in 0..300 {
            it.cut_out(part(at * 12_000 + 1_000, at * 12_000 + 3_500 + at * 7));
        }
    };
    let played = Played::default();
    {
        let mut plays = played.lock();
        let ground = image::RgbaImage::from_pixel(1560, 956, image::Rgba([90, 140, 200, 255]));
        plays.ground = Some(Arc::new(ground));
        plays.small = 240;
        let track = |by: u64| (0..length / 20).map(|it| ((it * by) % 255) as u8).collect();
        plays.strip = Arc::new(StripNow {
            loudness: vec![track(37), track(91)],
            each: Millis(20),
            is_complete: true,
        });
    }
    let mut changes = Changes::first(&recorded);
    change(&mut changes);
    Desk::with(
        cut_before("An hour", recorded, changes, &played),
        played,
        cx,
    )
}

fn say(name: &str, mut times: Vec<Duration>) -> f64 {
    times.sort();
    let in_ms = |time: Duration| time.as_secs_f64() * 1_000.0;
    let (middle, most) = (in_ms(times[times.len() / 2]), in_ms(times[times.len() - 1]));
    println!("{name:<44} {middle:>6.1} ms, at most {most:>6.1}");
    middle
}

/// So often, each with the drawing that comes of it.
fn measure(
    name: &str,
    desk: &Desk,
    cx: &mut TestAppContext,
    mut does: impl FnMut(&mut FilmWindow, u16, &mut Window, &mut Context<FilmWindow>),
) -> f64 {
    let times = (0..60).map(|step| {
        let start = Instant::now();
        desk.window
            .update(cx, |film, window, cx| {
                does(film, step, window, cx);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        start.elapsed()
    });
    let times = times.collect();
    say(name, times)
}

#[gpui::test]
#[ignore = "measures"]
fn an_hour_with_three_hundred_cuts(cx: &mut TestAppContext) {
    let desk = an_hour(cx);
    desk.view(cx).simulate_scale_factor_change(2.0);
    measure("drawing all of it", &desk, cx, |_, _, _, _| ());
    let wheel = |at: Place<Pixels>, up: bool| ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(0.0, if up { 1.0 } else { -1.0 })),
        ..ScrollEvent::default()
    };
    let middle = desk.at(1_800_000, cx);
    measure(
        "the wheel, closer and back",
        &desk,
        cx,
        |film, step, window, cx| {
            film.timeline_scrolled(&wheel(middle, step < 30), window, cx);
        },
    );
    desk.says("choose from 600 to 900 seconds", cx).unwrap();
    let from = desk.at(900_000, cx);
    desk.down(from, Modifiers::default(), cx);
    measure("pulling one end", &desk, cx, |film, step, window, cx| {
        let event = MouseMoveEvent {
            position: from + point(px(f32::from(step) * 3.0), px(0.0)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        };
        film.mouse_moved(&event, window, cx);
    });
    desk.up(from, cx);
    desk.gives(Order::Play, cx);
    let playing = measure("one picture while it plays", &desk, cx, |film, _, _, cx| {
        film.look(cx);
    });
    // Thirty of them have to fit into a second, and the rest of the app wants its turn, too.
    println!("{:.0}% of the time of a picture", playing / 33.3 * 100.0);
}
