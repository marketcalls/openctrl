//! Pictures to work on, of a window of our own.

use super::*;
use crate::taking::trial::{differs, take};
use crate::windows::taking::WindowsCamera;
use openctrl_core::screen::Place;
use openctrl_core::taking::{Camera, Of, Shot, ShownWindow, Subject, What};

/// The window of the test, as the camera lists it.
fn listed(bench: &Bench) -> ShownWindow {
    let shown = WindowsCamera.shown().unwrap();
    println!("{:?}, {} windows", shown.displays, shown.windows.len());
    let number = system::in_front(bench.handle).window;
    let mut windows = shown.windows.into_iter();
    windows
        .find(|it| it.number == number)
        .expect("the window of the test is not in the list")
}

fn shoot(of: Of, without: &[u64]) -> Shot {
    let subject = Subject {
        of,
        pointer: false,
        without: without.to_vec(),
    };
    let begin = Instant::now();
    let shot = WindowsCamera.shoot(&subject).unwrap();
    println!("{shot:?} after {:?}", begin.elapsed());
    shot
}

/// Without the frame, whose corners can be round and whose edge can shine through.
fn inside(window: &ShownWindow) -> Place {
    Place {
        x: window.place.x + 30.0,
        y: window.place.y + 60.0,
        width: window.place.width - 60.0,
        height: window.place.height - 90.0,
    }
}

#[test]
#[ignore = "needs a screen"]
fn a_picture_to_work_on_says_what_is_in_the_window() {
    let mut bench = Bench::new();
    let window = listed(&bench);
    assert!(!window.is_beside);
    let taken = take(&mut bench.windows, What::Front).unwrap();
    assert_eq!(taken.place, window.place);
    let area = system::seen(bench.handle).unwrap();
    assert_eq!(
        (taken.width, taken.height),
        (area.width().unsigned_abs(), area.height().unsigned_abs())
    );
    assert_eq!(taken.title, TITLE);
    assert!(taken.seen.iter().any(|it| it.name == "Send"));
    assert!(
        !taken.secrets.is_empty(),
        "a field for a password is in sight"
    );
    assert!(!format!("{:?}", taken.seen).contains("sesame"));
}

#[test]
#[ignore = "needs a screen"]
fn a_window_looks_the_same_alone_and_on_the_screen() {
    let bench = Bench::new();
    let window = listed(&bench);
    let inside = inside(&window);
    let alone = shoot(Of::Window(window.number), &[])
        .cut_to(inside)
        .unwrap();
    let on_screen = shoot(Of::Area(inside), &[]);
    let differ = differs(&alone, &on_screen);
    println!("{differ} of 100 pixels differ");
    // A caret blinks, and nothing else moves.
    assert!(differ <= 2);
}

#[test]
#[ignore = "needs a screen"]
fn a_window_that_must_not_be_in_the_picture_is_painted_over() {
    let bench = Bench::new();
    let window = listed(&bench);
    let shot = shoot(Of::Area(inside(&window)), &[window.number]);
    let pixels = shot.rgba.as_chunks::<4>().0;
    let others = pixels.iter().filter(|it| **it != pixels[0]).count();
    println!("{others} of {} pixels have another color", pixels.len());
    assert_eq!(others, 0);
    assert_eq!(pixels[0][3], 255);
}

#[test]
#[ignore = "needs a screen"]
fn the_whole_screen_has_all_pixels_of_every_display() {
    let _bench = Bench::new();
    let shown = WindowsCamera.shown().unwrap();
    let shot = shoot(Of::Screen, &[]);
    assert_eq!(shot.parts.len(), shown.displays.len());
    for (part, display) in shot.parts.iter().zip(&shown.displays) {
        assert_eq!((part.place, part.scale), (display.place, display.scale));
    }
    let pixels = shown.displays.iter().map(|it| {
        let side = |points: f32| (points * it.scale).round() as usize;
        side(it.place.width) * side(it.place.height)
    });
    let pixels: usize = pixels.sum();
    let filled = shot.rgba.as_chunks::<4>().0.iter();
    assert_eq!(filled.filter(|it| it[3] == 255).count(), pixels);
}
