//! How long the mouse waits with many marks and with pictures of all sizes:
//!
//! `cargo test -p openctrl-ui --lib photo::tests::speed -- --ignored --nocapture`
//!
//! The window is not optimized in a test, so it is faster in the app.

use super::*;
use gpui::MouseMoveEvent;
use openctrl_core::editor::{Area, At, Setting};
use openctrl_picture::Painter;
use std::time::{Duration, Instant};

const MOVES: u16 = 60;

/// So many of every kind, all over the picture.
fn marks(count: usize, (width, height): (f32, f32)) -> Vec<Order> {
    let tools = [
        Tool::Shape,
        Tool::Arrow,
        Tool::Text,
        Tool::Steps,
        Tool::Marker,
        Tool::Bubble,
        Tool::Hide,
        Tool::Symbol,
        Tool::Line,
        Tool::Magnify,
    ];
    let places = (0..count).zip(tools.into_iter().cycle());
    let orders = places.map(|(number, tool)| {
        let part = |step: usize| ((number * step) % count) as f32 / count as f32;
        let (wide, high) = ((width / 8.0).min(180.0), (height / 8.0).min(120.0));
        let place = Area {
            x: part(7) * (width - wide),
            y: part(13) * (height - high),
            width: wide,
            height: high,
        };
        Order::Put {
            tool,
            settings: vec![Setting::Words(format!("Mark {number}"))],
            at: At::Area(place),
        }
    });
    orders.collect()
}

fn in_the_middle(times: &mut [Duration]) -> (f64, f64) {
    times.sort();
    let in_ms = |time: Duration| time.as_secs_f64() * 1000.0;
    (in_ms(times[times.len() / 2]), in_ms(times[times.len() - 1]))
}

/// A shape is dragged across the picture. First how long the window takes for each move, and then how long the picture takes that
/// is drawn away from it.
fn drag(name: &str, (width, height): (u32, u32), zoom: Option<f32>, cx: &mut TestAppContext) {
    let desk = Desk::with(sheet(width, height), FakeHost::default(), cx);
    desk.view(cx).simulate_scale_factor_change(2.0);
    let sides = (width as f32, height as f32);
    for order in marks(50, sides) {
        let _ = desk.hear(vec![order], cx);
    }
    if let Some(zoom) = zoom {
        let to = openctrl_core::editor::Amount::To(zoom);
        desk.hear(vec![Order::Zoom(Some(to))], cx);
    }
    desk.take(Tool::Shape, cx);
    let middle = (sides.0 / 2.0, sides.1 / 2.0);
    desk.down(middle, cx);
    let (mut window, mut picture) = (Vec::new(), Vec::new());
    for step in 1..=MOVES {
        let far = f32::from(step) * (sides.0 / 3.0 / f32::from(MOVES));
        let position = desk.at(middle.0 + far, middle.1 + far.min(sides.1 / 3.0), cx);
        let event = MouseMoveEvent {
            position,
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        };
        let start = Instant::now();
        desk.window
            .update(cx, |editor, window, cx| {
                editor.mouse_moved(&event, window, cx)
            })
            .unwrap();
        window.push(start.elapsed());
        let start = Instant::now();
        cx.run_until_parked();
        picture.push(start.elapsed());
    }
    desk.up((middle.0 + 10.0, middle.1 + 10.0), cx);
    let (window, picture) = (in_the_middle(&mut window), in_the_middle(&mut picture));
    println!(
        "{name:<44} window {:>6.1} ms, at most {:>6.1}; picture {:>6.1} ms, at most {:>6.1}",
        window.0, window.1, picture.0, picture.1
    );
}

#[gpui::test]
#[ignore = "measures"]
fn dragging_with_fifty_marks(cx: &mut TestAppContext) {
    drag(
        "the page of the design, 1560 x 1040",
        (1560, 1040),
        None,
        cx,
    );
    drag("a fine display, 2880 x 1800", (2880, 1800), None, cx);
    drag("the same, twice as large", (2880, 1800), Some(2.0), cx);
    drag("a very small picture, 200 x 40", (200, 40), None, cx);
    drag(
        "a long page, 1600 x 30000, all of it",
        (1600, 30_000),
        None,
        cx,
    );
    drag(
        "a long page, each pixel as one",
        (1600, 30_000),
        Some(1.0),
        cx,
    );
}

/// The time of the painter alone, and of making its picture one for the screen.
#[test]
#[ignore = "measures"]
fn the_parts_of_a_drawing() {
    for (width, height, zoom) in [(2880, 1800, 1.0), (1600, 30_000, 0.5)] {
        let mut painter = Painter::new(letters());
        let sheet = sheet(width, height);
        let start = Instant::now();
        let picture = painter.draw(&sheet, zoom);
        let drawn = start.elapsed();
        let start = Instant::now();
        let again = painter.draw(&sheet, zoom);
        let (second, pixels) = (start.elapsed(), again.width() * again.height());
        let start = Instant::now();
        let _ = crate::photo::draw::for_the_screen(picture);
        let for_it = start.elapsed();
        println!("{pixels} pixels: first {drawn:?}, then {second:?}, for the screen {for_it:?}");
    }
}

/// In megabytes. Nothing on a system without this command.
fn memory() -> Option<u64> {
    let id = std::process::id().to_string();
    let asked = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &id])
        .output();
    let words = String::from_utf8(asked.ok()?.stdout).ok()?;
    words
        .trim()
        .parse::<u64>()
        .ok()
        .map(|kilobytes| kilobytes / 1024)
}

/// As many moves as the mouse makes in a minute, each with its drawing.
#[gpui::test]
#[ignore = "measures"]
fn the_memory_after_a_minute_of_dragging(cx: &mut TestAppContext) {
    let desk = Desk::with(sheet(2880, 1800), FakeHost::default(), cx);
    desk.view(cx).simulate_scale_factor_change(2.0);
    for order in marks(50, (2880.0, 1800.0)) {
        let _ = desk.hear(vec![order], cx);
    }
    desk.take(Tool::Shape, cx);
    desk.drag((1300.0, 800.0), (1500.0, 950.0), cx);
    desk.down((1340.0, 820.0), cx);
    println!("before: {:?} MB", memory());
    let start = Instant::now();
    let mut moves = 0_u32;
    while start.elapsed() < Duration::from_secs(60) {
        moves += 1;
        let turn = (moves % 628) as f32 / 100.0;
        desk.pull(
            (1340.0 + 600.0 * turn.sin(), 820.0 + 300.0 * turn.cos()),
            cx,
        );
        cx.run_until_parked();
        if moves % 300 == 0 {
            println!("after {moves} moves: {:?} MB", memory());
        }
    }
    desk.up((1340.0, 820.0), cx);
    println!("{moves} moves in a minute, and then {:?} MB", memory());
}
